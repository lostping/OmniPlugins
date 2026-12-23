//! Check scenarios: realistic situations for every plugin, run against the release binaries
//! and turned into the pages under `docs/scenarios/`.
//!
//! - `cargo run -p xtask -- scenarios run [PLUGIN…] [--only ID] [--bin DIR]` runs the scenarios
//!   of this platform and writes `tests/scenarios/results/<plugin>-<platform>.json`.
//! - `cargo run -p xtask -- scenarios docs` renders `docs/scenarios/` from the scenario files
//!   and the recorded results.
//! - `cargo run -p xtask -- scenarios count` prints the number of scenarios per plugin.
//!
//! A scenario file `tests/scenarios/<plugin>.toml` holds named fixtures (test data) and the
//! scenarios. Every scenario is a list of steps: preparing files, running commands, starting
//! helper processes and running the check with the expected exit code and output.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, bail};
use omni_core::units::{format_duration, parse_duration};
use serde::{Deserialize, Serialize};

/// Longest time a single check or command may run.
const STEP_TIMEOUT: Duration = Duration::from_mins(2);

/// Paths shown in the documentation instead of the real temporary directories.
const SHOW_WINDOWS: (&str, &str) = (r"C:\omni\data", r"C:\omni");
const SHOW_LINUX: (&str, &str) = ("/tmp/omni/data", "/tmp/omni");
/// User name shown instead of the account that ran the scenarios (`{user}`).
const SHOW_USER: &str = "svc_monitor";

/// Host name shown instead of the machine that ran the scenarios (`{hostname}`).
const SHOW_HOST: &str = "icinga.example.com";

/// Name of the machine running the scenarios.
fn host_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        fs::read_to_string("/etc/hostname")
            .ok()
            .or_else(|| std::env::var("COMPUTERNAME").ok())
            .map(|n| n.trim().to_owned())
            .unwrap_or_default()
    })
    .clone()
}

/// The account running the scenarios.
fn current_user() -> String {
    std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Linux,
}

impl Platform {
    fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Linux => "Linux",
        }
    }

    fn shown(self) -> (&'static str, &'static str) {
        match self {
            Self::Windows => SHOW_WINDOWS,
            Self::Linux => SHOW_LINUX,
        }
    }
}

fn all_platforms() -> Vec<Platform> {
    vec![Platform::Windows, Platform::Linux]
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    plugin: String,
    title: String,
    intro: String,
    #[serde(default = "all_platforms")]
    platforms: Vec<Platform>,
    #[serde(default)]
    fixture: BTreeMap<String, Fixture>,
    #[serde(rename = "scenario", default)]
    scenarios: Vec<Scenario>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    /// Plain-language description shown in the "Test data" section.
    describe: String,
    #[serde(rename = "step", default)]
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    id: String,
    group: String,
    title: String,
    explain: String,
    platforms: Option<Vec<Platform>>,
    fixture: Option<String>,
    /// Reason why the scenario cannot run automatically; it is documented but not run.
    manual: Option<String>,
    /// Condition of the test machine the scenario needs (see [`Requirement`]). When it is
    /// not met, the run skips the scenario and keeps its last recorded result.
    requires: Option<Requirement>,
    #[serde(rename = "step", default)]
    steps: Vec<Step>,
}

impl Scenario {
    fn platforms<'a>(&'a self, suite: &'a Suite) -> &'a [Platform] {
        self.platforms.as_deref().unwrap_or(&suite.platforms)
    }
}

/// Condition of the test machine that a scenario needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Requirement {
    /// Windows: nobody is logged on at the console (the tester works over remote desktop).
    EmptyConsole,
}

impl Requirement {
    fn describe(self) -> &'static str {
        match self {
            Requirement::EmptyConsole => {
                "nobody is logged on at the console (the tester works over remote desktop)"
            }
        }
    }

    fn met(self) -> bool {
        match self {
            Requirement::EmptyConsole => cfg!(windows) && console_is_empty(),
        }
    }
}

/// Windows: has the console session no logged-on user?
fn console_is_empty() -> bool {
    const SCRIPT: &str = r#"Add-Type -Name W -Namespace X -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint WTSGetActiveConsoleSessionId(); [DllImport("wtsapi32.dll", CharSet=CharSet.Unicode)] public static extern bool WTSQuerySessionInformationW(IntPtr h, uint id, int cls, out IntPtr buf, out uint len); [DllImport("wtsapi32.dll")] public static extern void WTSFreeMemory(IntPtr p);'
$c = [X.W]::WTSGetActiveConsoleSessionId(); $b = [IntPtr]::Zero; $l = 0
if ([X.W]::WTSQuerySessionInformationW([IntPtr]::Zero, $c, 5, [ref]$b, [ref]$l)) {
  $u = [Runtime.InteropServices.Marshal]::PtrToStringUni($b); [X.W]::WTSFreeMemory($b)
  if ($u) { 'busy' } else { 'empty' }
} else { 'empty' }"#;
    Command::new("powershell")
        .args(["-NoProfile", "-Command", SCRIPT])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "empty")
}

/// One step; exactly one action field is set (or none: then it is only text).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    /// Text shown in the documentation before the step (replaces the generated text).
    say: Option<String>,
    /// Do not show the step in the documentation.
    #[serde(default)]
    hidden: bool,

    /// Run the check: `check_file -p {dir} -c 0` (split like a POSIX shell).
    check: Option<String>,
    /// Expected exit code of `check` (required) or `run` (default 0).
    exit: Option<i32>,
    #[serde(default)]
    expect: Vec<String>,
    #[serde(default)]
    expect_not: Vec<String>,
    #[serde(default)]
    expect_stderr: Vec<String>,
    /// Environment variables for `check`.
    #[serde(default)]
    env: BTreeMap<String, String>,
    /// Linux: run `check` as this user (with `runuser`).
    as_user: Option<String>,
    /// Show the output of `check` in the documentation (default true); for outputs that
    /// would list unrelated details of the test machine.
    show_output: Option<bool>,

    /// Write a file (relative to `{dir}`): `content` or `size` bytes of `x`.
    file: Option<String>,
    content: Option<String>,
    size: Option<u64>,
    /// `utf8` (default), `utf8-bom`, `utf16le`, `utf16le-bom`, `utf16be-bom`, `latin1`.
    encoding: Option<String>,
    /// Append `content` to a file.
    append: Option<String>,
    /// Modification time of `file`/`append`/`touch`, e.g. `2h` (= 2 hours ago).
    age: Option<String>,
    /// Set the modification time of an existing path to `age` (default: now).
    touch: Option<String>,
    mkdir: Option<String>,
    remove: Option<String>,
    /// Copy the xtask binary to `{dir}/<name>` (helper process with a chosen name).
    copy_self: Option<String>,

    /// Run a shell command (PowerShell on Windows, sh elsewhere).
    run: Option<String>,
    /// Start a program in the background (split like a POSIX shell, no shell); it is ended
    /// after the scenario.
    spawn: Option<String>,
    sleep: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Text,
    Check,
    File,
    Append,
    Touch,
    Mkdir,
    Remove,
    CopySelf,
    Run,
    Spawn,
    Sleep,
}

impl Step {
    fn action(&self) -> anyhow::Result<Action> {
        let set = [
            (self.check.is_some(), Action::Check),
            (self.file.is_some(), Action::File),
            (self.append.is_some(), Action::Append),
            (self.touch.is_some(), Action::Touch),
            (self.mkdir.is_some(), Action::Mkdir),
            (self.remove.is_some(), Action::Remove),
            (self.copy_self.is_some(), Action::CopySelf),
            (self.run.is_some(), Action::Run),
            (self.spawn.is_some(), Action::Spawn),
            (self.sleep.is_some(), Action::Sleep),
        ];
        let mut found = set.iter().filter(|(on, _)| *on).map(|(_, a)| *a);
        match (found.next(), found.next()) {
            (None, _) => Ok(Action::Text),
            (Some(a), None) => {
                if a == Action::Check && self.exit.is_none() {
                    bail!(
                        "check step without `exit`: {}",
                        self.check.as_deref().unwrap_or("")
                    );
                }
                Ok(a)
            }
            _ => bail!("a step has more than one action"),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct SuiteResult {
    plugin: String,
    platform: Platform,
    version: String,
    scenarios: Vec<ScenarioResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ScenarioResult {
    id: String,
    passed: bool,
    /// Version of an older run whose result was kept because the scenario's requirement
    /// was not met in the latest run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recorded_with: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    checks: Vec<CheckResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CheckResult {
    /// Command as shown in the documentation.
    command: String,
    exit: i32,
    stdout: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    stderr: String,
}

pub fn main(root: &Path, args: &[String]) -> anyhow::Result<()> {
    match args.first().map(String::as_str) {
        Some("run") => run_cmd(root, &args[1..]),
        Some("docs") => docs(root),
        Some("count") => count(root),
        _ => bail!("usage: cargo run -p xtask -- scenarios run|docs|count"),
    }
}

fn load_suites(root: &Path) -> anyhow::Result<Vec<Suite>> {
    let dir = root.join("tests/scenarios");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();
    let mut suites = Vec::new();
    for f in files {
        let text =
            fs::read_to_string(&f).with_context(|| format!("cannot read {}", f.display()))?;
        let suite: Suite = toml::from_str(&text)
            .with_context(|| format!("invalid scenario file {}", f.display()))?;
        validate(&suite).with_context(|| format!("in {}", f.display()))?;
        suites.push(suite);
    }
    Ok(suites)
}

fn validate(suite: &Suite) -> anyhow::Result<()> {
    let mut ids = std::collections::HashSet::new();
    for (name, f) in &suite.fixture {
        for s in &f.steps {
            s.action().with_context(|| format!("fixture {name}"))?;
        }
    }
    for sc in &suite.scenarios {
        if !ids.insert(&sc.id) {
            bail!("duplicate scenario id {}", sc.id);
        }
        if let Some(f) = &sc.fixture
            && !suite.fixture.contains_key(f)
        {
            bail!("scenario {}: unknown fixture {f}", sc.id);
        }
        let mut checks = 0;
        for s in &sc.steps {
            if s.action().with_context(|| format!("scenario {}", sc.id))? == Action::Check {
                checks += 1;
            }
        }
        if checks == 0 {
            bail!("scenario {} runs no check", sc.id);
        }
    }
    Ok(())
}

fn count(root: &Path) -> anyhow::Result<()> {
    let suites = load_suites(root)?;
    let mut total = 0;
    for s in &suites {
        let manual = s.scenarios.iter().filter(|c| c.manual.is_some()).count();
        println!(
            "{:<20} {:>4}  ({manual} not automated)",
            s.plugin,
            s.scenarios.len()
        );
        total += s.scenarios.len();
    }
    println!("{:<20} {total:>4}", "total");
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// running

struct Options {
    plugins: Vec<String>,
    only: Option<String>,
    bin: Option<PathBuf>,
}

fn parse_options(args: &[String]) -> anyhow::Result<Options> {
    let mut o = Options {
        plugins: Vec::new(),
        only: None,
        bin: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--only" => o.only = Some(it.next().context("--only needs an ID")?.clone()),
            "--bin" => o.bin = Some(PathBuf::from(it.next().context("--bin needs a directory")?)),
            p if p.starts_with('-') => bail!("unknown option {p}"),
            p => o.plugins.push(p.to_owned()),
        }
    }
    Ok(o)
}

fn run_cmd(root: &Path, args: &[String]) -> anyhow::Result<()> {
    let opts = parse_options(args)?;
    let bin = opts.bin.clone().unwrap_or_else(|| {
        std::env::var_os("CARGO_TARGET_DIR")
            .map_or_else(|| root.join("target"), PathBuf::from)
            .join("release")
    });
    let platform = Platform::current();
    let mut failed = Vec::new();
    let mut ran = 0;
    let mut skipped = 0;
    for suite in load_suites(root)? {
        if !opts.plugins.is_empty() && !opts.plugins.contains(&suite.plugin) {
            continue;
        }
        let previous = load_results(root, &suite.plugin).remove(&platform);
        let mut result = SuiteResult {
            plugin: suite.plugin.clone(),
            platform,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            scenarios: Vec::new(),
        };
        for sc in &suite.scenarios {
            if sc.manual.is_some()
                || !sc.platforms(&suite).contains(&platform)
                || opts.only.as_ref().is_some_and(|o| o != &sc.id)
            {
                continue;
            }
            if let Some(req) = sc.requires
                && !req.met()
            {
                skipped += 1;
                println!(
                    "skip {} {} (needs: {})",
                    suite.plugin,
                    sc.id,
                    req.describe()
                );
                let kept = previous.as_ref().and_then(|p| {
                    let r = p.scenarios.iter().find(|r| r.id == sc.id && r.passed)?;
                    let mut r = r.clone();
                    r.recorded_with.get_or_insert_with(|| p.version.clone());
                    Some(r)
                });
                result.scenarios.extend(kept);
                continue;
            }
            ran += 1;
            let r = run_scenario(root, &bin, &suite, sc, platform);
            let mark = if r.passed { "ok  " } else { "FAIL" };
            println!("{mark} {} {}", suite.plugin, sc.id);
            if let Some(e) = &r.error {
                println!("     {}", e.replace('\n', "\n     "));
                failed.push(format!("{} {}", suite.plugin, sc.id));
            }
            result.scenarios.push(r);
        }
        if opts.only.is_none() && !result.scenarios.is_empty() {
            let dir = root.join("tests/scenarios/results");
            fs::create_dir_all(&dir)?;
            let path = dir.join(format!("{}-{}.json", suite.plugin, platform.name()));
            fs::write(
                &path,
                [serde_json::to_vec_pretty(&result)?, b"\n".to_vec()].concat(),
            )?;
        }
    }
    if skipped > 0 {
        println!("{skipped} scenarios skipped (requirement not met, last result kept)");
    }
    println!("{ran} scenarios, {} failed", failed.len());
    if !failed.is_empty() {
        bail!("failed: {}", failed.join(", "));
    }
    Ok(())
}

/// Per-scenario environment: temporary directories, binaries, started helper processes.
struct Ctx {
    platform: Platform,
    tmp: PathBuf,
    dir: PathBuf,
    bin: PathBuf,
    helpers: PathBuf,
    /// Value of `{uniq}`: unique per scenario run, left out in the documentation, so that
    /// e.g. event sources of earlier runs do not count.
    uniq: String,
    children: Vec<Child>,
}

impl Ctx {
    fn exe(&self) -> &'static str {
        if self.platform == Platform::Windows {
            ".exe"
        } else {
            ""
        }
    }

    /// Placeholders with the real paths.
    fn subst(&self, s: &str) -> String {
        subst_time(s)
            .replace("{dir}", &self.dir.to_string_lossy())
            .replace("{state}", &self.tmp.join("state.json").to_string_lossy())
            .replace("{tmp}", &self.tmp.to_string_lossy())
            .replace("{helpers}", &self.helpers.to_string_lossy())
            .replace("{exe}", self.exe())
            .replace("{user}", &current_user())
            .replace("{uniq}", &self.uniq)
            .replace("{session}", &session_id())
            .replace("{hostname}", &host_name())
    }

    fn path(&self, rel: &str) -> PathBuf {
        let p = PathBuf::from(self.subst(rel));
        if p.is_absolute() { p } else { self.dir.join(p) }
    }

    /// Real paths in output replaced by the documented ones.
    fn shown(&self, s: &str) -> String {
        let (dir, tmp) = self.platform.shown();
        let s = s
            .replace(&*self.dir.to_string_lossy(), dir)
            .replace(&*self.tmp.to_string_lossy(), tmp)
            .replace(&self.uniq, "")
            .replace("{hostname}", SHOW_HOST);
        let host = host_name();
        let s = if host.is_empty() {
            s
        } else {
            s.replace(&host, SHOW_HOST)
        };
        let user = current_user();
        if user.is_empty() {
            s
        } else {
            s.replace(&user, SHOW_USER)
        }
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        for c in &mut self.children {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn run_scenario(
    root: &Path,
    bin: &Path,
    suite: &Suite,
    sc: &Scenario,
    platform: Platform,
) -> ScenarioResult {
    let mut result = ScenarioResult {
        id: sc.id.clone(),
        passed: false,
        recorded_with: None,
        error: None,
        checks: Vec::new(),
    };
    let tmp = std::env::temp_dir()
        .join("omni-scenarios")
        .join(&suite.plugin)
        .join(&sc.id);
    remove_tree(&tmp);
    let mut ctx = Ctx {
        platform,
        dir: tmp.join("data"),
        tmp,
        bin: bin.to_path_buf(),
        helpers: root.join("tests/scenarios/helpers"),
        uniq: format!(
            "-u{:06x}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos()
                    ^ u32::try_from(d.as_secs() & 0xffff_ffff).unwrap_or(0))
                & 0x00ff_ffff
        ),
        children: Vec::new(),
    };
    let outcome = (|| -> anyhow::Result<()> {
        fs::create_dir_all(&ctx.dir)?;
        if let Some(f) = &sc.fixture {
            for step in &suite.fixture[f].steps {
                exec(&mut ctx, step, &suite.plugin, &mut Vec::new())?;
            }
        }
        for step in &sc.steps {
            exec(&mut ctx, step, &suite.plugin, &mut result.checks)?;
        }
        Ok(())
    })();
    drop(ctx);
    match outcome {
        Ok(()) => result.passed = true,
        Err(e) => result.error = Some(format!("{e:#}")),
    }
    result
}

fn exec(
    ctx: &mut Ctx,
    step: &Step,
    plugin: &str,
    checks: &mut Vec<CheckResult>,
) -> anyhow::Result<()> {
    match step.action()? {
        Action::Text => {}
        Action::Check => checks.push(check(ctx, step, plugin)?),
        Action::File => write_file(ctx, step)?,
        Action::Append => {
            let path = ctx.path(step.append.as_deref().unwrap_or_default());
            let mut data = fs::read(&path).unwrap_or_default();
            data.extend(encode(
                step.content.as_deref().unwrap_or(""),
                step.encoding.as_deref(),
            )?);
            fs::write(&path, data)
                .with_context(|| format!("cannot append to {}", path.display()))?;
            set_age(&path, step.age.as_deref())?;
        }
        Action::Touch => set_age(
            &ctx.path(step.touch.as_deref().unwrap_or_default()),
            Some(step.age.as_deref().unwrap_or("0s")),
        )?,
        Action::Mkdir => fs::create_dir_all(ctx.path(step.mkdir.as_deref().unwrap_or_default()))?,
        Action::Remove => {
            let p = ctx.path(step.remove.as_deref().unwrap_or_default());
            if p.is_dir() {
                fs::remove_dir_all(&p)?;
            } else {
                fs::remove_file(&p).with_context(|| format!("cannot remove {}", p.display()))?;
            }
        }
        Action::CopySelf => {
            let name = format!(
                "{}{}",
                step.copy_self.as_deref().unwrap_or_default(),
                ctx.exe()
            );
            fs::copy(std::env::current_exe()?, ctx.dir.join(name))?;
        }
        Action::Run => run_shell(ctx, step)?,
        Action::Spawn => {
            let argv = split(step.spawn.as_deref().unwrap_or_default())?;
            let argv: Vec<String> = argv.iter().map(|a| ctx.subst(a)).collect();
            let program = resolve(ctx, &argv[0]);
            let child = Command::new(program)
                .args(&argv[1..])
                .current_dir(&ctx.dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .with_context(|| format!("cannot start {}", argv[0]))?;
            ctx.children.push(child);
        }
        Action::Sleep => std::thread::sleep(
            parse_duration(step.sleep.as_deref().unwrap_or_default(), "s")
                .context("invalid sleep")?,
        ),
    }
    Ok(())
}

/// Time placeholders, so scenarios with weekdays and time windows work at any time:
/// `{weekday}` / `{weekday+1}` (today / tomorrow as `Mon`…`Sun`) and `{now-1h}`, `{now+2h}`
/// (local time `HH:MM`, whole hours from -23 to +23), plus dates as `<date:FORMAT>` or
/// `<date-1:FORMAT>` (days back, `strftime` format, e.g. `<date:%Y-%m-%d>`).
fn subst_time(s: &str) -> String {
    use jiff::{ToSpan as _, ZonedDateTime};
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    if !s.contains('{') && !s.contains("<date") {
        return s.to_owned();
    }
    let now = ZonedDateTime::now();
    let mut s = s.to_owned();
    while let Some(start) = s.find("<date") {
        let Some(len) = s[start..].find('>') else {
            break;
        };
        let inner = &s[start + 5..start + len];
        let (days, format) = inner.split_once(':').unwrap_or((inner, "%Y-%m-%d"));
        let days: i64 = days.trim_start_matches('-').parse().unwrap_or(0);
        let text = (&now - days.days()).strftime(format).to_string();
        s.replace_range(start..=start + len, &text);
    }
    let today = usize::from(now.weekday().to_monday_zero_offset().unsigned_abs());
    let mut out = s
        .replace("{weekday}", DAYS[today])
        .replace("{weekday+1}", DAYS[(today + 1) % 7]);
    for h in 1..24 {
        for (sign, delta) in [('-', -h), ('+', h)] {
            let key = format!("{{now{sign}{h}h}}");
            if out.contains(&key) {
                let t = &now + delta.hours();
                out = out.replace(&key, &t.strftime("%H:%M").to_string());
            }
        }
    }
    out
}

/// Windows session of the scenario run (`{session}`), "0" elsewhere.
fn session_id() -> String {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        if !cfg!(windows) {
            return "0".to_owned();
        }
        Command::new("powershell")
            .args(["-NoProfile", "-Command", "(Get-Process -Id $PID).SessionId"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default()
    })
    .clone()
}

/// Removes a scenario directory; folders made unreadable by a scenario get their
/// permissions back first.
fn remove_tree(path: &Path) {
    if !path.exists() || fs::remove_dir_all(path).is_ok() {
        return;
    }
    let p = path.to_string_lossy().into_owned();
    let _ = if cfg!(windows) {
        Command::new("icacls")
            .args([&p, "/reset", "/T", "/C", "/Q"])
            .output()
    } else {
        Command::new("chmod").args(["-R", "u+rwx", &p]).output()
    };
    let _ = fs::remove_dir_all(path);
}

/// `omni-worker` started from `{dir}` (helper copies), everything else via PATH.
fn resolve(ctx: &Ctx, program: &str) -> PathBuf {
    let local = ctx.dir.join(format!("{program}{}", ctx.exe()));
    if local.exists() {
        local
    } else {
        PathBuf::from(program)
    }
}

fn split(s: &str) -> anyhow::Result<Vec<String>> {
    let argv = shlex::split(s).with_context(|| format!("cannot split command: {s}"))?;
    if argv.is_empty() {
        bail!("empty command");
    }
    Ok(argv)
}

fn write_file(ctx: &Ctx, step: &Step) -> anyhow::Result<()> {
    let path = ctx.path(step.file.as_deref().unwrap_or_default());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let data = match (&step.content, step.size) {
        (Some(c), _) => encode(c, step.encoding.as_deref())?,
        (None, Some(n)) => vec![b'x'; usize::try_from(n)?],
        (None, None) => Vec::new(),
    };
    fs::write(&path, data).with_context(|| format!("cannot write {}", path.display()))?;
    set_age(&path, step.age.as_deref())
}

fn encode(text: &str, encoding: Option<&str>) -> anyhow::Result<Vec<u8>> {
    let utf16 = |be: bool, bom: bool| {
        let mut v = Vec::new();
        if bom {
            v.extend(if be { [0xFE, 0xFF] } else { [0xFF, 0xFE] });
        }
        for u in text.encode_utf16() {
            v.extend(if be { u.to_be_bytes() } else { u.to_le_bytes() });
        }
        v
    };
    Ok(match encoding.unwrap_or("utf8") {
        "utf8" => text.as_bytes().to_vec(),
        "utf8-bom" => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        "utf16le" => utf16(false, false),
        "utf16le-bom" => utf16(false, true),
        "utf16be-bom" => utf16(true, true),
        "latin1" => text
            .chars()
            .map(|c| u8::try_from(u32::from(c)).context("character outside Latin-1"))
            .collect::<anyhow::Result<_>>()?,
        other => bail!("unknown encoding {other}"),
    })
}

fn set_age(path: &Path, age: Option<&str>) -> anyhow::Result<()> {
    let Some(age) = age else { return Ok(()) };
    let d = parse_duration(age, "s").with_context(|| format!("invalid age {age}"))?;
    let t = SystemTime::now() - d;
    let mut options = fs::File::options();
    if cfg!(windows) {
        options.write(true);
    } else {
        options.read(true); // enough for the owner, and directories cannot be opened to write
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        options.custom_flags(0x0200_0000); // FILE_FLAG_BACKUP_SEMANTICS: allows directories
    }
    options
        .open(path)
        .and_then(|f| f.set_modified(t))
        .with_context(|| format!("cannot set the time of {}", path.display()))
}

fn run_shell(ctx: &Ctx, step: &Step) -> anyhow::Result<()> {
    let cmd = ctx.subst(step.run.as_deref().unwrap_or_default());
    let mut c = if ctx.platform == Platform::Windows {
        let mut c = Command::new("powershell");
        c.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &cmd,
        ]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", &cmd]);
        c
    };
    c.current_dir(&ctx.dir)
        .env("DIR", &ctx.dir)
        .env("TMPDIR_OMNI", &ctx.tmp);
    let (code, out, err) = wait(c)?;
    let want = step.exit.unwrap_or(0);
    if code != want {
        bail!("command exited with {code} (expected {want}): {cmd}\n{out}{err}");
    }
    Ok(())
}

/// Runs a command with a timeout; returns exit code, stdout and stderr.
fn wait(mut cmd: Command) -> anyhow::Result<(i32, String, String)> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("cannot start the command")?;
    let reader = |r: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut s);
            }
            String::from_utf8_lossy(&s).into_owned()
        })
    };
    let out = reader(
        child
            .stdout
            .take()
            .map(|r| Box::new(r) as Box<dyn std::io::Read + Send>),
    );
    let err = reader(
        child
            .stderr
            .take()
            .map(|r| Box::new(r) as Box<dyn std::io::Read + Send>),
    );
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > STEP_TIMEOUT {
            let _ = child.kill();
            bail!("timed out after {}", format_duration(STEP_TIMEOUT));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    Ok((status.code().unwrap_or(-1), out, err))
}

fn check(ctx: &Ctx, step: &Step, plugin: &str) -> anyhow::Result<CheckResult> {
    let raw = step.check.as_deref().unwrap_or_default();
    let argv = split(raw)?;
    if argv[0] != plugin && !argv[0].starts_with("check_") {
        bail!("check step must start with a plugin name: {raw}");
    }
    let program = ctx.bin.join(format!("{}{}", argv[0], ctx.exe()));
    let check_args: Vec<String> = argv[1..].iter().map(|a| ctx.subst(a)).collect();
    let mut cmd = match &step.as_user {
        Some(user) => {
            let mut c = Command::new("runuser");
            c.args(["-u", user, "--"]).arg(&program);
            c
        }
        None => Command::new(&program),
    };
    let env: Vec<(String, String)> = step
        .env
        .iter()
        .map(|(k, v)| (k.clone(), ctx.subst(v)))
        .collect();
    cmd.args(&check_args).current_dir(&ctx.dir).envs(env);
    let (code, stdout, stderr) = wait(cmd).with_context(|| format!("running {raw}"))?;
    // outputs not shown in the documentation are not recorded either, only the status line
    let recorded = if step.show_output == Some(false) {
        stdout.lines().next().unwrap_or_default()
    } else {
        stdout.trim_end()
    };
    let shown = CheckResult {
        command: shown_command(ctx, raw),
        exit: code,
        stdout: ctx.shown(recorded),
        stderr: ctx.shown(stderr.trim_end()),
    };
    let want = step.exit.unwrap_or_default();
    let mut problems = Vec::new();
    if code != want {
        problems.push(format!("exit code {code}, expected {want}"));
    }
    for e in &step.expect {
        if !stdout.contains(&ctx.subst(e)) {
            problems.push(format!("output lacks {e:?}"));
        }
    }
    for e in &step.expect_not {
        if stdout.contains(&ctx.subst(e)) {
            problems.push(format!("output contains {e:?}"));
        }
    }
    for e in &step.expect_stderr {
        if !stderr.contains(&ctx.subst(e)) {
            problems.push(format!("stderr lacks {e:?}"));
        }
    }
    if !problems.is_empty() {
        bail!(
            "{raw}\n{}\n--- stdout\n{}\n--- stderr\n{}",
            problems.join("; "),
            stdout.trim_end(),
            stderr.trim_end()
        );
    }
    Ok(shown)
}

/// The command line as documented: placeholders replaced by the shown paths.
fn shown_command(ctx: &Ctx, raw: &str) -> String {
    let (dir, tmp) = ctx.platform.shown();
    let separator = if ctx.platform == Platform::Windows {
        '\\'
    } else {
        '/'
    };
    subst_time(raw)
        .replace("{dir}", dir)
        .replace("{state}", &format!("{tmp}{separator}state.json"))
        .replace("{tmp}", tmp)
        .replace("{exe}", "")
        .replace("{user}", SHOW_USER)
        .replace("{uniq}", "")
        .replace("{session}", &session_id())
        .replace("{hostname}", SHOW_HOST)
}

// ---------------------------------------------------------------------------------------------
// documentation

fn load_results(root: &Path, plugin: &str) -> BTreeMap<Platform, SuiteResult> {
    let mut map = BTreeMap::new();
    for p in all_platforms() {
        let path = root
            .join("tests/scenarios/results")
            .join(format!("{plugin}-{}.json", p.name()));
        if let Ok(data) = fs::read(&path)
            && let Ok(r) = serde_json::from_slice::<SuiteResult>(&data)
        {
            map.insert(p, r);
        }
    }
    map
}

fn docs(root: &Path) -> anyhow::Result<()> {
    let suites = load_suites(root)?;
    let out = root.join("docs/scenarios");
    fs::create_dir_all(&out)?;
    let mut index = String::from(
        "# Check scenarios\n\nEvery page shows realistic situations for one check: what the \
         situation is, the command, the real output and the result. All scenarios are run \
         automatically against the release binaries (`cargo run -p xtask -- scenarios run`), \
         so the outputs are real.\n\n| Page | Scenarios |\n|---|---|\n",
    );
    let mut total = 0;
    for suite in &suites {
        let results = load_results(root, &suite.plugin);
        let page = render_suite(suite, &results)?;
        fs::write(out.join(format!("{}.md", suite.plugin)), page)?;
        let _ = writeln!(
            index,
            "| [{}]({}.md) | {} |",
            suite.title,
            suite.plugin,
            suite.scenarios.len()
        );
        total += suite.scenarios.len();
    }
    let _ = writeln!(index, "| **Total** | **{total}** |");
    fs::write(out.join("README.md"), index)?;
    println!("{} pages, {total} scenarios", suites.len());
    Ok(())
}

fn state_name(code: i32) -> &'static str {
    match code {
        0 => "OK",
        1 => "WARNING",
        2 => "CRITICAL",
        _ => "UNKNOWN",
    }
}

fn render_suite(
    suite: &Suite,
    results: &BTreeMap<Platform, SuiteResult>,
) -> anyhow::Result<String> {
    let mut md = format!("# {}\n\n{}\n\n", suite.title, suite.intro.trim());
    md.push_str(
        "Each scenario explains the situation, shows the command with its real output and the \
         resulting state (exit code). Paths of the test data are shown as `C:\\omni\\data` \
         (Windows) or `/tmp/omni/data` (Linux).\n\n",
    );
    let versions: Vec<String> = results
        .values()
        .map(|r| format!("{} {}", r.platform.label(), r.version))
        .collect();
    if !versions.is_empty() {
        let _ = writeln!(md, "Tested with: {}.\n", versions.join(", "));
    }

    // table of contents
    let mut groups: Vec<&str> = Vec::new();
    for sc in &suite.scenarios {
        if !groups.contains(&sc.group.as_str()) {
            groups.push(&sc.group);
        }
    }
    md.push_str("## Contents\n\n");
    let mut n = 0;
    for g in &groups {
        let _ = writeln!(md, "- **{g}**");
        for sc in suite.scenarios.iter().filter(|s| &s.group == g) {
            n += 1;
            let _ = writeln!(md, "  - [{n}. {}](#{})", sc.title, anchor(n, &sc.title));
        }
    }
    md.push('\n');

    if !suite.fixture.is_empty() {
        md.push_str("## Test data\n\n");
        for (name, f) in &suite.fixture {
            let _ = writeln!(md, "- **{name}**: {}", f.describe.trim());
        }
        md.push('\n');
    }

    let mut n = 0;
    for g in &groups {
        let _ = writeln!(md, "## {g}\n");
        for sc in suite.scenarios.iter().filter(|s| &s.group == g) {
            n += 1;
            render_scenario(&mut md, n, suite, sc, results)
                .with_context(|| format!("scenario {}", sc.id))?;
        }
    }
    Ok(md)
}

/// GitHub/Gitea style anchor of `### {n}. {title}`.
fn anchor(n: usize, title: &str) -> String {
    let text = format!("{n}. {title}").to_lowercase();
    text.chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

fn render_scenario(
    md: &mut String,
    n: usize,
    suite: &Suite,
    sc: &Scenario,
    results: &BTreeMap<Platform, SuiteResult>,
) -> anyhow::Result<()> {
    let _ = writeln!(md, "### {n}. {}\n", sc.title);
    let platforms = sc.platforms(suite);
    if platforms.len() == 1 && platforms != suite.platforms.as_slice() {
        let _ = writeln!(md, "*{} only.*\n", platforms[0].label());
    }
    let _ = writeln!(md, "{}\n", sc.explain.trim());
    if let Some(f) = &sc.fixture {
        let _ = writeln!(md, "Test data: **{f}** (see [Test data](#test-data)).\n");
    }

    // result of the first platform that ran it
    let result = platforms.iter().find_map(|p| {
        results
            .get(p)
            .and_then(|r| r.scenarios.iter().find(|s| s.id == sc.id))
            .map(|s| (*p, s))
    });
    if let Some(req) = sc.requires {
        let _ = writeln!(md, "*Needs a test machine on which {}.*\n", req.describe());
    }
    if let Some((_, r)) = result
        && let Some(v) = &r.recorded_with
    {
        let _ = writeln!(
            md,
            "> Recorded with version {v}; the latest run did not meet the requirement above.\n"
        );
    }
    if let Some(reason) = &sc.manual {
        let _ = writeln!(md, "> **Not tested automatically:** {}\n", reason.trim());
    } else if result.is_none() {
        bail!(
            "no recorded result (run `xtask scenarios run {}` first)",
            suite.plugin
        );
    }
    if let Some((_, r)) = result
        && !r.passed
    {
        bail!(
            "the recorded run failed: {}",
            r.error.as_deref().unwrap_or("")
        );
    }
    let shown = result.map_or(Platform::Windows, |(p, _)| p);
    let mut checks = result.map(|(_, r)| r.checks.iter());
    for step in &sc.steps {
        if step.hidden {
            if step.action()? == Action::Check {
                checks.as_mut().and_then(Iterator::next);
            }
            continue;
        }
        match step.action()? {
            Action::Check => {
                if let Some(say) = &step.say {
                    let _ = writeln!(md, "{}\n", say.trim());
                }
                let c = checks.as_mut().and_then(Iterator::next);
                render_check(md, step, c, shown);
            }
            _ => render_setup(md, step, shown),
        }
    }
    Ok(())
}

fn render_check(md: &mut String, step: &Step, result: Option<&CheckResult>, platform: Platform) {
    let raw = step.check.as_deref().unwrap_or_default();
    let (dir, tmp) = platform.shown();
    let separator = if platform == Platform::Windows {
        '\\'
    } else {
        '/'
    };
    let command = result.map_or_else(
        || {
            raw.replace("{dir}", dir)
                .replace("{state}", &format!("{tmp}{separator}state.json"))
                .replace("{tmp}", tmp)
                .replace("{exe}", "")
                .replace("{user}", SHOW_USER)
                .replace("{uniq}", "")
        },
        |r| r.command.clone(),
    );
    let mut env: Vec<String> = step
        .env
        .iter()
        .map(|(k, v)| {
            format!(
                "export {k}={}",
                shell_quote(&v.replace("{hostname}", SHOW_HOST))
            )
        })
        .collect();
    if let Some(u) = &step.as_user {
        env.insert(0, format!("# as user {u}:"));
    }
    md.push_str("```sh\n");
    for e in &env {
        let _ = writeln!(md, "{e}");
    }
    let _ = writeln!(md, "{command}\n```\n");
    let code = result.map_or(step.exit.unwrap_or_default(), |r| r.exit);
    if let Some(r) = result
        && step.show_output != Some(false)
    {
        md.push_str("```text\n");
        let _ = writeln!(md, "{}", r.stdout);
        if !r.stderr.is_empty() && !step.expect_stderr.is_empty() {
            let _ = writeln!(md, "{}", r.stderr);
        }
        md.push_str("```\n\n");
    }
    let _ = writeln!(md, "Result: **{}** (exit code {code})\n", state_name(code));
}

/// Value quoted for a POSIX shell when it contains special characters.
fn shell_quote(v: &str) -> String {
    if v.chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_./:@%+=,".contains(c))
    {
        v.to_owned()
    } else {
        format!("'{}'", v.replace('\'', "'\\''"))
    }
}

fn render_setup(md: &mut String, step: &Step, platform: Platform) {
    let (dir, tmp) = platform.shown();
    let state = if platform == Platform::Windows {
        format!("{tmp}\\state.json")
    } else {
        format!("{tmp}/state.json")
    };
    let name = |p: &str| {
        subst_time(p)
            .replace("{dir}", dir)
            .replace("{state}", &state)
            .replace("{exe}", "")
            .replace("{uniq}", "")
    };
    let ago = step
        .age
        .as_deref()
        .and_then(|a| parse_duration(a, "s").ok())
        .map(|d| format!(", modified {} ago", format_duration(d)));
    let text = match step.action() {
        Ok(Action::Text) => String::new(),
        Ok(Action::File) => {
            let f = name(step.file.as_deref().unwrap_or_default());
            match (&step.content, step.size) {
                (Some(_), _) => format!("Create `{f}`{}:", ago.clone().unwrap_or_default()),
                (None, Some(s)) => format!(
                    "Create `{f}` ({s} bytes{})",
                    ago.clone().unwrap_or_default()
                ),
                (None, None) => format!(
                    "Create the empty file `{f}`{}",
                    ago.clone().unwrap_or_default()
                ),
            }
        }
        Ok(Action::Append) => format!(
            "Append to `{}`:",
            name(step.append.as_deref().unwrap_or_default())
        ),
        Ok(Action::Touch) => format!(
            "Set the modification time of `{}` to {}",
            name(step.touch.as_deref().unwrap_or_default()),
            ago.map_or_else(
                || "now".to_owned(),
                |a| a.trim_start_matches(", modified ").to_owned()
            )
        ),
        Ok(Action::Mkdir) => format!(
            "Create the folder `{}`",
            name(step.mkdir.as_deref().unwrap_or_default())
        ),
        Ok(Action::Remove) => format!(
            "Delete `{}`",
            name(step.remove.as_deref().unwrap_or_default())
        ),
        Ok(Action::Sleep) => format!("Wait {}", step.sleep.as_deref().unwrap_or_default()),
        Ok(Action::Run | Action::Spawn | Action::CopySelf | Action::Check) | Err(_) => {
            String::new()
        }
    };
    let text = step.say.as_deref().map_or(text, |s| s.trim().to_owned());
    if !text.is_empty() {
        let _ = writeln!(md, "{text}\n");
    }
    if matches!(step.action(), Ok(Action::File | Action::Append))
        && let Some(c) = &step.content
    {
        let _ = writeln!(md, "```text\n{}\n```\n", c.trim_end().replace('\r', ""));
    }
}

/// Helper processes for the scenarios (run from a copy of the xtask binary).
pub fn helper(args: &[String]) -> anyhow::Result<()> {
    let num = |i: usize, what: &str| -> anyhow::Result<u64> {
        args.get(i)
            .with_context(|| format!("missing {what}"))?
            .parse()
            .with_context(|| format!("invalid {what}"))
    };
    match args.first().map(String::as_str) {
        // sleeper SECONDS
        Some("sleep") => std::thread::sleep(Duration::from_secs(num(1, "seconds")?)),
        // burn SECONDS: keep one CPU core busy
        Some("burn") => {
            let end = Instant::now() + Duration::from_secs(num(1, "seconds")?);
            let mut x: u64 = 0;
            while Instant::now() < end {
                for i in 0..100_000u64 {
                    x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(i));
                }
            }
        }
        // hog MEGABYTES SECONDS: hold resident memory
        Some("hog") => {
            let mb = usize::try_from(num(1, "megabytes")?)?;
            let mut v = vec![0u8; mb * 1024 * 1024];
            for (i, b) in v.iter_mut().enumerate().step_by(4096) {
                *b = u8::try_from(i % 251).unwrap_or_default();
            }
            std::hint::black_box(&v);
            std::thread::sleep(Duration::from_secs(num(2, "seconds")?));
        }
        _ => bail!("usage: xtask helper sleep SECS | burn SECS | hog MB SECS"),
    }
    Ok(())
}
