//! Reading performance counters with the PDH API.

use std::collections::BTreeMap;
use std::ptr;
use std::time::Duration;

use windows_sys::Win32::System::Performance::{
    PDH_CSTATUS_BAD_COUNTERNAME, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_NO_COUNTER,
    PDH_CSTATUS_NO_INSTANCE, PDH_CSTATUS_NO_OBJECT, PDH_CSTATUS_VALID_DATA,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_INVALID_DATA,
    PDH_MORE_DATA, PDH_NO_DATA, PdhAddCounterW, PdhAddEnglishCounterW, PdhCloseQuery,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};

/// `PDH_FMT_NOCAP100`: do not cap percentages at 100 (multi-core process CPU).
const FMT_NOCAP100: u32 = 0x8000;

/// Result for one counter path.
#[derive(Debug)]
pub enum Reading {
    /// Instance name (empty for counters without instances) → samples.
    Values(BTreeMap<String, Vec<f64>>),
    /// Object, counter or instance does not exist (with the reason).
    Missing(String),
}

struct Query(PDH_HQUERY);

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the handle came from PdhOpenQueryW and is closed once.
        unsafe { PdhCloseQuery(self.0) };
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a NUL-terminated UTF-16 string.
///
/// # Safety
/// `p` must be null or point to a NUL-terminated UTF-16 string.
unsafe fn wide(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0;
    // SAFETY: the caller guarantees a terminating NUL.
    while unsafe { *p.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` elements were just read.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) })
}

fn missing_reason(status: u32) -> Option<&'static str> {
    match status {
        PDH_CSTATUS_NO_OBJECT => Some("object not found"),
        PDH_CSTATUS_NO_COUNTER => Some("counter not found"),
        PDH_CSTATUS_NO_INSTANCE | PDH_NO_DATA | PDH_INVALID_DATA => Some("instance not found"),
        PDH_CSTATUS_BAD_COUNTERNAME => Some("invalid counter path"),
        _ => None,
    }
}

/// Collects `samples` values per counter, `interval` apart, after a first baseline
/// collection (rate counters such as CPU % need two collections).
pub fn read(
    paths: &[String],
    localized: bool,
    samples: u32,
    interval: Duration,
) -> anyhow::Result<Vec<Reading>> {
    let mut handle: PDH_HQUERY = ptr::null_mut();
    // SAFETY: null data source = real-time data.
    let status = unsafe { PdhOpenQueryW(ptr::null(), 0, &raw mut handle) };
    if status != 0 {
        anyhow::bail!("cannot open PDH query (0x{status:08X})");
    }
    let query = Query(handle);

    let mut counters: Vec<Result<PDH_HCOUNTER, String>> = Vec::new();
    for path in paths {
        let wpath = to_wide(path);
        let mut counter: PDH_HCOUNTER = ptr::null_mut();
        // SAFETY: valid query handle and NUL-terminated path.
        let status = unsafe {
            if localized {
                PdhAddCounterW(query.0, wpath.as_ptr(), 0, &raw mut counter)
            } else {
                PdhAddEnglishCounterW(query.0, wpath.as_ptr(), 0, &raw mut counter)
            }
        };
        counters.push(match status {
            0 => Ok(counter),
            s => {
                Err(missing_reason(s).map_or_else(|| format!("PDH error 0x{s:08X}"), str::to_owned))
            }
        });
    }

    let mut values: Vec<BTreeMap<String, Vec<f64>>> = vec![BTreeMap::new(); paths.len()];
    let mut errors: Vec<Option<String>> =
        counters.iter().map(|c| c.as_ref().err().cloned()).collect();
    // SAFETY: valid query handle; the first collection is only the baseline.
    unsafe { PdhCollectQueryData(query.0) };
    for _ in 0..samples.max(1) {
        std::thread::sleep(interval);
        // SAFETY: valid query handle
        unsafe { PdhCollectQueryData(query.0) };
        for (i, c) in counters.iter().enumerate() {
            let Ok(counter) = c else { continue };
            match items(*counter) {
                Ok(list) => {
                    for (name, v) in list {
                        values[i].entry(name).or_default().push(v);
                    }
                }
                Err(e) => errors[i] = Some(e),
            }
        }
    }

    Ok(values
        .into_iter()
        .zip(errors)
        .map(|(v, e)| match e {
            Some(reason) if v.is_empty() => Reading::Missing(reason),
            _ if v.is_empty() => Reading::Missing("no instances".to_owned()),
            _ => Reading::Values(v),
        })
        .collect())
}

/// Current values of all instances of a counter.
fn items(counter: PDH_HCOUNTER) -> Result<Vec<(String, f64)>, String> {
    let format = PDH_FMT_DOUBLE | FMT_NOCAP100;
    let (mut size, mut count) = (0u32, 0u32);
    // SAFETY: size query with a null buffer.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            format,
            &raw mut size,
            &raw mut count,
            ptr::null_mut(),
        )
    };
    if status == 0 {
        return Ok(Vec::new()); // wildcard without instances
    }
    if status != PDH_MORE_DATA {
        return Err(missing_reason(status)
            .map_or_else(|| format!("PDH error 0x{status:08X}"), str::to_owned));
    }
    // u64 storage keeps the items aligned
    let mut buf: Vec<u64> = vec![0; (size as usize).div_ceil(8)];
    let items = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // SAFETY: the buffer has the size PDH asked for.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(counter, format, &raw mut size, &raw mut count, items)
    };
    if status != 0 {
        return Err(missing_reason(status)
            .map_or_else(|| format!("PDH error 0x{status:08X}"), str::to_owned));
    }
    let mut out = Vec::new();
    // PDH returns same-named instances (several svchost) under one name; number them like
    // Perfmon does (svchost, svchost#1, ...) so they are not merged
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for i in 0..count as usize {
        // SAFETY: PDH wrote `count` items; names point into the same buffer.
        let item = unsafe { &*items.add(i) };
        let st = item.FmtValue.CStatus;
        if st != PDH_CSTATUS_VALID_DATA && st != PDH_CSTATUS_NEW_DATA {
            continue;
        }
        // SAFETY: valid name pointer; the value is a double because of PDH_FMT_DOUBLE.
        let (name, value) = unsafe { (wide(item.szName), item.FmtValue.Anonymous.doubleValue) };
        let n = seen.entry(name.clone()).or_insert(0);
        let name = if *n == 0 { name } else { format!("{name}#{n}") };
        *n += 1;
        out.push((name, value));
    }
    Ok(out)
}
