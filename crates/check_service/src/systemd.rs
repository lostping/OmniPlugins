//! Reading services from systemd over D-Bus (system bus, no privileges needed).

use std::collections::{BTreeMap, HashMap};

use anyhow::Context;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Proxy};

use crate::model::{Service, StartType, SvcState, UnitInfo, is_enabled, unit_state};

const DEST: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const UNIT: &str = "org.freedesktop.systemd1.Unit";
const SERVICE: &str = "org.freedesktop.systemd1.Service";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// One entry of `ListUnits`.
type UnitRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

type Props = HashMap<String, OwnedVariant>;

/// A service known from `ListUnits` (loaded) and/or `ListUnitFiles` (installed).
#[derive(Debug, Default)]
struct Candidate {
    description: String,
    active: String,
    path: Option<OwnedObjectPath>,
    file_state: Option<String>,
}

struct Systemd {
    conn: Connection,
}

impl Systemd {
    async fn manager(&self) -> zbus::Result<Proxy<'_>> {
        Proxy::new(&self.conn, DEST, MANAGER_PATH, MANAGER).await
    }

    async fn props(&self, path: &OwnedObjectPath, interface: &str) -> zbus::Result<Props> {
        Proxy::new(&self.conn, DEST, path.as_ref(), PROPERTIES)
            .await?
            .call("GetAll", &(interface,))
            .await
    }

    async fn load(&self, name: &str) -> zbus::Result<OwnedObjectPath> {
        self.manager().await?.call("LoadUnit", &(name,)).await
    }

    /// `true` if one of the units is active.
    async fn any_active(&self, names: &[String]) -> bool {
        for name in names {
            let Ok(path) = self.load(name).await else {
                continue;
            };
            if let Ok(p) = self.props(&path, UNIT).await
                && text(&p, "ActiveState") == "active"
            {
                return true;
            }
        }
        false
    }

    /// Full details of one service; `None` if the unit does not exist.
    async fn service(&self, name: &str, cand: &Candidate) -> anyhow::Result<Option<Service>> {
        let path = match &cand.path {
            Some(p) => p.clone(),
            None => match self.load(name).await {
                Ok(p) => p,
                Err(_) => return Ok(None), // invalid unit name
            },
        };
        let unit = self
            .props(&path, UNIT)
            .await
            .with_context(|| format!("cannot read unit {name}"))?;
        if text(&unit, "LoadState") == "not-found" {
            return Ok(None);
        }
        let svc = self.props(&path, SERVICE).await.unwrap_or_default();
        let mut info = UnitInfo {
            active: text(&unit, "ActiveState"),
            condition_checked: number(&unit, "ConditionTimestamp") > 0,
            condition_met: flag(&unit, "ConditionResult"),
            kind: text(&svc, "Type"),
            result: text(&svc, "Result"),
            started: number(&svc, "ExecMainStartTimestamp") > 0,
            dbus_activated: strings(&unit, "Names")
                .iter()
                .any(|n| n.starts_with("dbus-org.")),
            trigger_active: false,
        };
        if info.active == "inactive" {
            info.trigger_active = self.any_active(&strings(&unit, "TriggeredBy")).await;
        }
        Ok(Some(Service {
            name: name.to_owned(),
            display: text(&unit, "Description"),
            state: unit_state(&info),
            start: StartType::Unit(text(&unit, "UnitFileState")),
        }))
    }
}

/// Which installed unit files to list besides the loaded units. Listing makes systemd scan
/// all unit directories (about 0.5 s), so it is skipped where it is not needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Files {
    /// Only loaded units (plus the exact names given)
    None,
    /// Enabled unit files (`--auto`)
    Enabled,
    /// All service unit files (name patterns)
    All,
}

/// System services: loaded ones and installed unit files as selected by `files` (no
/// templates `foo@.service`).
///
/// Details (start type, oneshot result, conditions, triggers) are read only for services
/// accepted by `need`, for the unit names in `extra` (exact names that may be aliases or
/// instances not loaded yet) and, with `auto`, for enabled services.
pub fn read_services(
    files: Files,
    auto: bool,
    extra: &[String],
    need: impl Fn(&str, &str) -> bool,
) -> anyhow::Result<Vec<Service>> {
    zbus::block_on(read_async(files, auto, extra, need))
}

async fn read_async(
    files: Files,
    auto: bool,
    extra: &[String],
    need: impl Fn(&str, &str) -> bool,
) -> anyhow::Result<Vec<Service>> {
    // zbus already includes the cause in its message; no error chain, so it is not repeated
    let conn = Connection::system()
        .await
        .map_err(|e| anyhow::anyhow!("cannot connect to the D-Bus system bus: {e}"))?;
    let sd = Systemd { conn };
    let manager = sd.manager().await?;
    let units: Vec<UnitRow> = manager
        .call("ListUnits", &())
        .await
        .context("cannot list systemd units")?;
    let files: Vec<(String, String)> = match files {
        Files::None => Vec::new(),
        Files::Enabled => unit_files(&manager, &["enabled", "enabled-runtime"]).await?,
        Files::All => unit_files(&manager, &[]).await?,
    };

    let mut cands: BTreeMap<String, Candidate> = BTreeMap::new();
    for (name, description, load, active, _, _, path, ..) in units {
        if name.ends_with(".service") && load != "not-found" {
            cands.insert(
                name,
                Candidate {
                    description,
                    active,
                    path: Some(path),
                    file_state: None,
                },
            );
        }
    }
    for (path, state) in files {
        let name = path.rsplit('/').next().unwrap_or(&path);
        if name.ends_with(".service") && !name.ends_with("@.service") {
            let c = cands.entry(name.to_owned()).or_default();
            c.file_state.get_or_insert(state);
        }
    }
    let mut extra_cands = Vec::new();
    for name in extra {
        if !cands.contains_key(name) {
            extra_cands.push(name.clone());
            cands.insert(name.clone(), Candidate::default());
        }
    }

    let mut services = Vec::new();
    for (name, cand) in &cands {
        let wanted = need(name, &cand.description)
            || extra_cands.contains(name)
            || (auto
                && (cand.file_state.as_deref().is_some_and(is_enabled)
                    // instances (getty@tty1) have no unit file of their own
                    || (cand.path.is_some() && name.contains('@'))));
        if wanted {
            if let Some(s) = sd.service(name, cand).await? {
                services.push(s);
            }
        } else if !extra_cands.contains(name) {
            // only needed for "not found"; the state is not looked at
            services.push(Service {
                name: name.clone(),
                display: cand.description.clone(),
                state: if cand.active == "active" {
                    SvcState::Running
                } else {
                    SvcState::Stopped
                },
                start: StartType::Unit(cand.file_state.clone().unwrap_or_default()),
            });
        }
    }
    Ok(services)
}

/// Service unit files with one of the given states (all states if empty).
async fn unit_files(manager: &Proxy<'_>, states: &[&str]) -> anyhow::Result<Vec<(String, String)>> {
    let found: zbus::Result<Vec<(String, String)>> = manager
        .call("ListUnitFilesByPatterns", &(states, &["*.service"]))
        .await;
    if let Ok(f) = found {
        return Ok(f);
    }
    // systemd < 230: no pattern filter
    let all: Vec<(String, String)> = manager
        .call("ListUnitFiles", &())
        .await
        .context("cannot list systemd unit files")?;
    Ok(all
        .into_iter()
        .filter(|(_, st)| states.is_empty() || states.contains(&st.as_str()))
        .collect())
}

fn text(p: &Props, key: &str) -> String {
    p.get(key)
        .and_then(|v| <&str>::try_from(v).ok())
        .unwrap_or_default()
        .to_owned()
}

fn number(p: &Props, key: &str) -> u64 {
    p.get(key).and_then(|v| u64::try_from(v).ok()).unwrap_or(0)
}

fn flag(p: &Props, key: &str) -> bool {
    p.get(key)
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false)
}

fn strings(p: &Props, key: &str) -> Vec<String> {
    p.get(key)
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .unwrap_or_default()
}
