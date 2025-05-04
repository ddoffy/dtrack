use nmea::Nmea;
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

// create a macro to replace log with a log, write to a file
macro_rules! log {
    ($($arg:tt)*) => ({
        use std::fs::OpenOptions;
        use std::io::Write;

        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open("gps_log.txt")
            .unwrap();
        writeln!(file, $($arg)*).unwrap();
    })
}

#[derive(Debug)]
struct Satellite {
    prn: u32,
    snr: Option<f32>,
    gnss_type: String,
}

struct GpsData {
    latitude: Option<f64>,
    longitude: Option<f64>,
    altitude: Option<f32>,
    satellites: Option<Vec<Satellite>>,
    timestamp: Option<String>,
    vdop: Option<f32>,
    hdop: Option<f32>,
    pdop: Option<f32>,
    geoid_height: Option<f32>,
    speed: Option<f32>,
    course: Option<f32>,
}

// Define a struct to deserialize the relevant part of the Nominatim response
#[derive(Deserialize, Debug)]
struct NominatimResponse {
    display_name: String,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // List available ports
    println!("Available ports:");
    match serialport::available_ports() {
        Ok(ports) => {
            if ports.is_empty() {
                println!("  No ports found. Check if your devices are connected.");
                return Ok(());
            }

            for (i, port) in ports.iter().enumerate() {
                println!("  {}: {}", i + 1, port.port_name);
            }
        }
        Err(e) => {
            println!("Error listing ports: {}", e);
            return Err(Box::new(e));
        }
    }

    // Get port selections from user
    println!("\nEnter the number for GPS Module #1:");
    let mut input = String::new();
    std::io::stdin().read_line(&mut input);
    let port_idx1 = input.trim().parse::<usize>().unwrap() - 1;

    println!("Enter the number for GPS Module #2:");
    input.clear();
    std::io::stdin().read_line(&mut input);
    let port_idx2 = input.trim().parse::<usize>().unwrap() - 1;

    // Get port names
    let ports = serialport::available_ports()?;
    let port_name1 = &ports[port_idx1].port_name;
    let port_name2 = &ports[port_idx2].port_name;

    // Shared GPS data structures
    let gps_data1 = Arc::new(Mutex::new(GpsData {
        latitude: None,
        longitude: None,
        altitude: None,
        satellites: None,
        timestamp: None,
        vdop: None,
        hdop: None,
        pdop: None,
        geoid_height: None,
        speed: None,
        course: None,
    }));

    let gps_data2 = Arc::new(Mutex::new(GpsData {
        latitude: None,
        longitude: None,
        altitude: None,
        satellites: None,
        timestamp: None,
        vdop: None,
        hdop: None,
        pdop: None,
        geoid_height: None,
        speed: None,
        course: None,
    }));

    // Clone references for threads
    let gps1_ref = Arc::clone(&gps_data1);
    let gps2_ref = Arc::clone(&gps_data2);
    let port1_name = port_name1.clone();
    let port2_name = port_name2.clone();

    // Start GPS module 1 in a separate thread
    let handle1 = thread::spawn(move || {
        if let Err(e) = process_gps_module(&port1_name, 1, gps1_ref) {
            log!("Error in GPS module 1: {}", e);
        }
    });

    // Start GPS module 2 in a separate thread
    let handle2 = thread::spawn(move || {
        if let Err(e) = process_gps_module(&port2_name, 2, gps2_ref) {
            log!("Error in GPS module 2: {}", e);
        }
    });

    // Main loop to display current data from both modules
    loop {
        // Clear screen (approximately)
        print!("\x1B[2J\x1B[1;1H");

        // Display data from module 1
        log!("=== GPS Module #1 ({}) ===", port_name1);
        let data1 = gps_data1.lock().unwrap();
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(display_gps_data(&data1));

        log!("\n=== GPS Module #2 ({}) ===", port_name2);
        let data2 = gps_data2.lock().unwrap();
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(display_gps_data(&data2));

        // Calculate and display averages if both have valid data
        if let (Some(lat1), Some(lon1), Some(lat2), Some(lon2)) = (
            data1.latitude,
            data1.longitude,
            data2.latitude,
            data2.longitude,
        ) {
            log!("\n=== Combined Data ===");
            let avg_lat = (lat1 + lat2) / 2.0;
            let avg_lon = (lon1 + lon2) / 2.0;
            log!("Average Position: Lat: {}, Lon: {}", avg_lat, avg_lon);
            let heading = calculate_heading(lat1, lon1, lat2, lon2);
            log!("Heading: {} degrees", heading);
        }

        println!("\nPress Ctrl+C to exit");

        thread::sleep(Duration::from_millis(1000));
    }
}

async fn display_gps_data(data: &GpsData) {
    if let Some(lat) = data.latitude {
        log!("Latitude: {} degrees", lat);
    } else {
        log!("Latitude: Not available");
    }

    if let Some(lon) = data.longitude {
        log!("Longitude: {} degrees", lon);
    } else {
        log!("Longitude: Not available");
    }

    if let Some(alt) = data.altitude {
        log!("Altitude: {} meters", alt);
    } else {
        log!("Altitude: Not available");
    }

    if let Some(sats) = data.satellites.as_ref() {
        for sat in sats {
            log!(
                "Satellite: PRN {} - SNR {} - GNSS Type {}",
                sat.prn,
                sat.snr.unwrap_or(0.0),
                sat.gnss_type
            );
        }
    } else {
        log!("Satellites: Not available");
    }

    if let Some(time) = &data.timestamp {
        log!("Timestamp: {}", time);
    } else {
        log!("Timestamp: Not available");
    }

    if let Some(vdop) = data.vdop {
        log!("VDOP: {}", vdop);
    } else {
        log!("VDOP: Not available");
    }
    if let Some(hdop) = data.hdop {
        log!("HDOP: {}", hdop);
    } else {
        log!("HDOP: Not available");
    }
    if let Some(pdop) = data.pdop {
        log!("PDOP: {}", pdop);
    } else {
        log!("PDOP: Not available");
    }
    if let Some(geoid) = data.geoid_height {
        log!("Geoid Height: {}", geoid);
    } else {
        log!("Geoid Height: Not available");
    }
    if let Some(speed) = data.speed {
        log!("Speed: {} m/s", speed);
    } else {
        log!("Speed: Not available");
    }
    if let Some(course) = data.course {
        log!("Course: {} degrees", course);
    } else {
        log!("Course: Not available");
    }

    // display location address
    if let (Some(lat), Some(lon)) = (data.latitude, data.longitude) {
        let location = detect_location(lat, lon).await;
        log!("Location: {}", location);
    } else {
        log!("Location: Not available");
    }
}

fn process_gps_module(
    port_name: &str,
    module_id: u8,
    gps_data: Arc<Mutex<GpsData>>,
) -> Result<(), Box<dyn std::error::Error>> {
    log!("Opening GPS module {} at {}", module_id, port_name);

    // Open serial port
    let port = serialport::new(port_name, 9600)
        .timeout(Duration::from_millis(1000))
        .open()?;

    // Setup buffered reader and NMEA parser
    let reader = BufReader::new(port);
    let mut nmea = Nmea::default();

    process_gps_data(reader, &mut nmea, gps_data, module_id)?;

    Ok(())
}

fn process_gps_data<R: BufRead>(
    mut reader: R,
    nmea: &mut Nmea,
    gps_data: Arc<Mutex<GpsData>>,
    module_id: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut line = String::new();

    log!("Monitoring GPS module {}...", module_id);

    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break, // End of stream
            Ok(_) => {
                // log!("Module {}: Received line: {}", module_id, line.trim());
                // Try parsing the NMEA sentence
                let trimmed_line = line.trim();
                if let Ok(_) = nmea.parse(trimmed_line) {
                    // Update shared GPS data
                    let mut data = gps_data.lock().unwrap();

                    data.longitude = nmea.longitude();
                    data.latitude = nmea.latitude();
                    data.altitude = nmea.altitude();

                    data.vdop = nmea.vdop;
                    data.hdop = nmea.hdop;
                    data.pdop = nmea.pdop;
                    data.geoid_height = nmea.geoid_altitude();
                    data.speed = nmea.speed_over_ground;
                    data.course = nmea.true_course;

                    // Calculate average position if both modules have valid data
                    let (lat, lon) = average_position(
                        data.latitude,
                        data.longitude,
                        nmea.latitude(),
                        nmea.longitude(),
                    );

                    data.latitude = lat;
                    data.longitude = lon;

                    // Calculate heading if both modules have valid data
                    if let (Some(lat1), Some(lon1), Some(lat2), Some(lon2)) = (
                        data.latitude,
                        data.longitude,
                        nmea.latitude(),
                        nmea.longitude(),
                    ) {
                        let heading = calculate_heading(lat1, lon1, lat2, lon2);
                        log!("Heading: {} degrees", heading);
                    }

                    // Log successful GPS data update (optional)
                    if let (Some(lat), Some(lon)) = (data.latitude, data.longitude) {
                        log!(
                            "Module {}: Position updated - Lat: {}, Lon: {}",
                            module_id,
                            lat,
                            lon
                        );
                    }

                    let satellites = nmea.satellites();
                    let mut sat_vec: Vec<Satellite> = Vec::new();
                    for sat in satellites {
                        let satellite = Satellite {
                            prn: sat.prn(),
                            snr: sat.snr(),
                            gnss_type: sat.gnss_type().to_string(),
                        };
                        sat_vec.push(satellite);
                    }

                    data.satellites = Some(sat_vec);

                    let timestamp = nmea.fix_timestamp();
                    if let Some(ts) = timestamp {
                        data.timestamp = Some(ts.to_string());
                    }
                }
            }
            Err(e) => {
                log!(
                    "Module {}: Error reading from serial port: {}",
                    module_id,
                    e
                );
                thread::sleep(Duration::from_secs(1));
                // Try to continue despite errors
            }
        }
    }

    Ok(())
}

fn calculate_heading(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    // Convert degrees to radians
    let lat1_rad = lat1.to_radians();
    let lon1_rad = lon1.to_radians();
    let lat2_rad = lat2.to_radians();
    let lon2_rad = lon2.to_radians();

    // Calculate heading
    let y = (lon2_rad - lon1_rad).sin() * lat2_rad.cos();
    let x = lat1_rad.cos() * lat2_rad.sin()
        - lat1_rad.sin() * lat2_rad.cos() * (lon2_rad - lon1_rad).cos();

    let heading = y.atan2(x).to_degrees();

    // Normalize to 0-360°
    (heading + 360.0) % 360.0
}

fn average_position(
    lat1: Option<f64>,
    lon1: Option<f64>,
    lat2: Option<f64>,
    lon2: Option<f64>,
) -> (Option<f64>, Option<f64>) {
    match (lat1, lon1, lat2, lon2) {
        (Some(lat1), Some(lon1), Some(lat2), Some(lon2)) => {
            // Both have valid positions, average them
            (Some((lat1 + lat2) / 2.0), Some((lon1 + lon2) / 2.0))
        }
        (Some(lat1), Some(lon1), None, None) => {
            // Only GPS 1 has valid position
            (Some(lat1), Some(lon1))
        }
        (None, None, Some(lat2), Some(lon2)) => {
            // Only GPS 2 has valid position
            (Some(lat2), Some(lon2))
        }
        _ => (None, None), // No valid position data
    }
}

// request open street map API to get the current location
async fn request_open_street_map_api(
    lat: f64,
    lon: f64,
) -> Result<String, Box<dyn std::error::Error>> {
    // IMPORTANT: Replace with your actual app name and contact email for the User-Agent.
    // See Nominatim Usage Policy: https://operations.osmfoundation.org/policies/nominatim/
    let client = reqwest::Client::builder()
        .user_agent("MyApp/1.0 (your-email@example.com)")
        .build()?;

    let url = format!(
        "https://nominatim.openstreetmap.org/reverse?format=json&lat={}&lon={}",
        lat, lon
    );

    let response = client.get(&url).send().await?;

    if response.status().is_success() {
        let nominatim_data = response.json::<NominatimResponse>().await?;
        log!("Response: {:?}", nominatim_data);
        Ok(nominatim_data.display_name)
    } else {
        Err(format!(
            "Nominatim API request failed with status: {}",
            response.status()
        )
        .into())
    }
}

// base on lat and long to detect the current location
// This function now needs to be async as it calls an async function
async fn detect_location(lat: f64, lon: f64) -> String {
    match request_open_street_map_api(lat, lon).await {
        Ok(address) => address,
        Err(e) => {
            log!("Error getting location from OpenStreetMap: {}", e);
            format!("Lat: {}, Lon: {} (Address lookup failed)", lat, lon)
        }
    }
}
