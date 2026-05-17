use std::fs::OpenOptions;
use std::io::{BufRead, BufReader};
use std::time::{Duration, Instant};
use chrono::Local;
use serde::{Serialize, Deserialize};
use tokio::sync::mpsc;

// esp32 setting
const BAUD_RATE: u32 = 115200;

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    let (serial_tx, mut serial_rx) = mpsc::channel::<(i32, i32, f64)>(100);
    let port_name = find_port().unwrap();
    let port = serialport::new(port_name, BAUD_RATE)
        .timeout(Duration::from_millis(50))
        .open()?;

    tokio::spawn(async move {
        let mut reader = BufReader::new(port);
        let mut line = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line).is_ok() {
                let vals: Vec<&str> = line.trim().split(',').collect();
                if vals.len() == 3 {
                    let ch0: i32 = vals[0].parse().unwrap_or(-1);
                    let ch1: i32 = vals[1].parse().unwrap_or(-1);
                    let lux: f64 = vals[2].parse().unwrap_or(-1.0);
                    let _ = serial_tx.send((ch0, ch1, lux)).await;
                }
            }
        }
    });

    let now = Local::now();
    let filename = format!("data_{}.csv", now.format("%d%H%M%S"));
    let file = OpenOptions::new()
        .append(true)
        .create(true)
        .write(true)
        .open(&filename)?;
    let mut wtr = csv::Writer::from_writer(file);

    let start = Instant::now();

    while let Some((ch0, ch1, lux)) = serial_rx.recv().await {
        let timestamp = (start.elapsed().as_millis() as f64) / 1000.0;
        let record = RawData { ch0, ch1, lux, timestamp };
        println!("{:?}", record);
        wtr.serialize(record)?;
        wtr.flush()?;
    }

    Ok(())
}

fn find_port() -> Option<String> {
    let ports = serialport::available_ports().ok()?;
    for port in ports {
        if let serialport::SerialPortType::UsbPort(info) = &port.port_type {
            // only for TSL2561
            if info.vid == 0x1a86 && info.pid == 0x7523 {
                return Some(port.port_name);
            }
        }
    }
    None
}

#[derive(Serialize, Deserialize, Debug)]
struct RawData {
    ch0: i32,
    ch1: i32,
    lux: f64,
    timestamp: f64,
}