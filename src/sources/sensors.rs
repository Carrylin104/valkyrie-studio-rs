use serde_json::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

#[derive(Default, Clone, Debug, serde::Serialize)]
pub struct ExtraSensors {
    pub cpu_temp: Option<f32>,
    pub cpu_power: Option<f32>,
    pub pump_rpm: Option<f32>,
    pub cpu_fan: Option<f32>,
    pub disk_temp: Option<f32>,
    pub gpu_hotspot: Option<f32>,
}

fn parse_value(node: &Value) -> Option<f32> {
    let raw = node.get("Value")?;
    if let Some(n) = raw.as_f64() {
        return Some(n as f32);
    }
    let s = raw.as_str()?.split_whitespace().next()?.replace(',', ".");
    s.trim_end_matches(['°', 'C', 'W', '%'])
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

fn walk(node: &Value, parent: &str, out: &mut ExtraSensors) {
    let text = node["Text"].as_str().unwrap_or("").to_lowercase();
    let sensor = node["SensorId"].as_str().unwrap_or("").to_lowercase();
    let category = node["Type"].as_str().unwrap_or("").to_ascii_lowercase();
    let unit = node["Value"].as_str().unwrap_or("").to_lowercase();
    let path = format!("{parent} {text}");
    let cpu = sensor.contains("cpu")
        || parent.contains("intel core")
        || parent.contains("amd ryzen")
        || text.contains("cpu");
    if let Some(n) = parse_value(node) {
        let is_temp =
            category == "temperature" || sensor.contains("/temperature/") || unit.contains("°c");
        if is_temp && (-50. ..=160.).contains(&n) {
            if cpu
                && (text.contains("package")
                    || text.contains("tctl")
                    || text.contains("tdie")
                    || text.contains("封装"))
            {
                out.cpu_temp = Some(n);
            } else if cpu
                && (text.contains("core max") || text == "cpu" || text.contains("核心最高"))
                && out.cpu_temp.is_none()
            {
                out.cpu_temp = Some(n);
            } else if text.contains("hot spot") || text.contains("hotspot") || text.contains("热点")
            {
                out.gpu_hotspot = Some(n);
            } else if sensor.contains("nvme")
                || sensor.contains("hdd")
                || sensor.contains("ssd")
                || parent.contains("nvme")
                || parent.contains("ssd")
            {
                out.disk_temp = Some(out.disk_temp.unwrap_or(n).max(n));
            }
        } else if (category == "power" || unit.ends_with(" w") || sensor.contains("/power/"))
            && cpu
            && (text.contains("package") || text.contains("封装"))
        {
            out.cpu_power = Some(n);
        } else if category == "fan" || unit.ends_with("rpm") || sensor.contains("/fan/") {
            if text.contains("pump") || text.contains("泵") {
                out.pump_rpm = Some(n);
            } else if cpu {
                out.cpu_fan = Some(n);
            }
        }
    }
    if let Some(list) = node.get("Children").and_then(Value::as_array) {
        for child in list {
            walk(child, &path, out);
        }
    }
}

fn body(bytes: &[u8]) -> Option<Vec<u8>> {
    let start = bytes.windows(4).position(|s| s == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&bytes[..start])
        .ok()?
        .to_ascii_lowercase();
    if !head.starts_with("http/1.") || !head.lines().next()?.contains(" 200 ") {
        return None;
    }
    let mut data = &bytes[start + 4..];
    if !head.contains("transfer-encoding: chunked") {
        return Some(data.to_vec());
    }
    let mut decoded = Vec::new();
    loop {
        let p = data.windows(2).position(|w| w == b"\r\n")?;
        let n = usize::from_str_radix(std::str::from_utf8(&data[..p]).ok()?.split(';').next()?, 16)
            .ok()?;
        if n == 0 {
            return Some(decoded);
        }
        data = &data[p + 2..];
        if n > data.len().saturating_sub(2) {
            return None;
        }
        decoded.extend_from_slice(&data[..n]);
        data = &data[n + 2..];
    }
}

/// Only called after the user enables this in the Sensors page. No network discovery.
pub(super) fn read_extra() -> Option<ExtraSensors> {
    let timeout = Duration::from_millis(350);
    let addr = SocketAddr::from(([127, 0, 0, 1], 8085));
    let mut stream = TcpStream::connect_timeout(&addr, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    stream
        .write_all(b"GET /data.json HTTP/1.0\r\nHost: 127.0.0.1:8085\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut data = Vec::new();
    stream.take(2097152).read_to_end(&mut data).ok()?;
    let root: Value = serde_json::from_slice(&body(&data)?).ok()?;
    root.get("Children")?.as_array()?;
    let mut out = ExtraSensors::default();
    walk(&root, "", &mut out);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn monitor_feed() {
        let json = serde_json::json!({"Children":[{"Text":"CPU Package","Value":"50,3 °C"},{"Text":"CPU Package","Value":"80.5 W"},{"Text":"CPU Fan","Value":"721 RPM"},{"Text":"Pump","Value":"2413 RPM"},{"Text":"GPU Hot Spot","Value":"77.5 °C"},{"Text":"SSD","Children":[{"Text":"Temperature","Value":"39 °C"}]}]});
        let mut extra = ExtraSensors::default();
        walk(&json, "", &mut extra);
        assert_eq!(extra.cpu_temp, Some(50.3));
        assert_eq!(extra.pump_rpm, Some(2413.));
        assert_eq!(extra.cpu_power, Some(80.5));
        assert_eq!(extra.cpu_fan, Some(721.));
        assert_eq!(extra.disk_temp, Some(39.));
        assert_eq!(extra.gpu_hotspot, Some(77.5));
    }
    #[test]
    fn chunk_framing() {
        assert_eq!(
            body(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n")
                .unwrap(),
            b"{}"
        );
    }
}
