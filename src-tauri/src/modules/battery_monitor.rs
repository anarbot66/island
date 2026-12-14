
use hidapi::HidApi;
use serde::Serialize;

const STEELSERIES_VID: u16 = 0x1038;
const STEELSERIES_PID: u16 = 0x1830;

const TEMPLE_VID: u16 = 0x040B;
const TEMPLE_PID: u16 = 0x0897;

const RIVAL3_USAGE_PAGE: u16 = 0xFFC0;
const RIVAL3_TIMEOUT_MS: i32 = 500;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HidDeviceInfo {
    pub name: String,
    pub manufacturer: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub path: String,
    pub device_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryStatus {
    pub device_name: String,
    pub battery_percent: Option<u8>,
    pub charging: Option<bool>,
    pub raw_report: Vec<u8>,
    pub message: String,
}

pub fn get_hid_devices() -> Result<Vec<HidDeviceInfo>, String> {
    let api = HidApi::new()
        .map_err(|e| format!("HIDAPI initialization failed: {e}"))?;

    let mut result = Vec::new();

    for device in api.device_list() {
        let device_type = match (device.vendor_id(), device.product_id()) {
            (STEELSERIES_VID, STEELSERIES_PID) => {
                "SteelSeries Rival 3 Wireless"
            }
            (TEMPLE_VID, TEMPLE_PID) => "Temple V2",
            _ => continue,
        };

        result.push(HidDeviceInfo {
            name: device
                .product_string()
                .unwrap_or("Unknown device")
                .to_string(),

            manufacturer: device
                .manufacturer_string()
                .unwrap_or("Unknown manufacturer")
                .to_string(),

            vendor_id: device.vendor_id(),
            product_id: device.product_id(),
            interface_number: device.interface_number(),
            usage_page: device.usage_page(),
            usage: device.usage(),
            path: device.path().to_string_lossy().into_owned(),
            device_type: device_type.to_string(),
        });
    }

    Ok(result)
}

fn parse_rival3_report(data: &[u8]) -> Option<(u8, Option<bool>)> {
    // HIDAPI includes report ID as the first byte.
    // This device uses report ID 0.
    let data = if data.first() == Some(&0) {
        &data[1..]
    } else {
        data
    };

    // Format A: response echoes AA.
    // [AA, battery, ..., charging]
    if data.len() >= 4 && data[0] == 0xAA {
        let percent = data[1];
        let charging = data[3];

        if percent <= 100 && charging <= 1 {
            return Some((percent, Some(charging == 1)));
        }
    }

    // Format B: short three-byte response.
    // [battery, unknown, charging]
    if data.len() >= 3 {
        let percent = data[0];
        let charging = data[2];

        if percent <= 100 && charging <= 1 {
            return Some((percent, Some(charging == 1)));
        }
    }

    None
}

pub fn get_rival3_battery() -> Result<BatteryStatus, String> {
    let api = HidApi::new()
        .map_err(|e| format!("HIDAPI initialization failed: {e}"))?;

    // Find only the documented vendor collection.
    let device_info = api
        .device_list()
        .find(|device| {
            device.vendor_id() == STEELSERIES_VID
                && device.product_id() == STEELSERIES_PID
                && device.usage_page() == RIVAL3_USAGE_PAGE
        })
        .ok_or_else(|| {
            "Rival 3 Wireless vendor HID collection not found".to_string()
        })?;

    let device = api
        .open_path(device_info.path())
        .map_err(|e| format!("Cannot open Rival 3 HID interface: {e}"))?;

    // 65-byte output report:
    // report ID 0, command AA 01, followed by zero padding.
    let mut request = [0u8; 65];
    request[0] = 0x00;
    request[1] = 0xAA;
    request[2] = 0x01;

    let written = device
        .write(&request)
        .map_err(|e| format!("Rival 3 battery request failed: {e}"))?;

    if written != request.len() {
        return Err(format!(
            "Incomplete HID request: sent {written} of {} bytes",
            request.len()
        ));
    }

    let mut response = [0u8; 65];

    let read = device
        .read_timeout(&mut response, RIVAL3_TIMEOUT_MS)
        .map_err(|e| format!("Rival 3 response read failed: {e}"))?;

    if read == 0 {
        return Ok(BatteryStatus {
            device_name: "SteelSeries Rival 3 Wireless".to_string(),
            battery_percent: None,
            charging: None,
            raw_report: Vec::new(),
            message: "No response. Mouse may be asleep or switched off.".to_string(),
        });
    }

    let raw_report = response[..read].to_vec();

    match parse_rival3_report(&raw_report) {
        Some((percent, charging)) => Ok(BatteryStatus {
            device_name: "SteelSeries Rival 3 Wireless".to_string(),
            battery_percent: Some(percent),
            charging,
            raw_report,
            message: "Battery response received.".to_string(),
        }),

        None => Ok(BatteryStatus {
            device_name: "SteelSeries Rival 3 Wireless".to_string(),
            battery_percent: None,
            charging: None,
            raw_report,
            message: "Unknown response format.".to_string(),
        }),
    }
}
