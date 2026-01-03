mod webots_api;
use webots_api::WebotsApi;
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use futures_util::{StreamExt, SinkExt};
use std::sync::Arc;
use tokio::sync::Mutex;
use serde::{Serialize, Deserialize};
use base64::{Engine as _, engine::general_purpose};

#[derive(Serialize, Deserialize, Clone, Debug)]
struct RobotState {
    camera_image: Option<String>, // Base64
    lidar_data: Vec<f32>,
    wheel_speeds: [f64; 4],
}

#[derive(Serialize, Deserialize, Debug)]
struct ControlCommand {
    wheel_speeds: [f64; 4],
}

#[tokio::main]
async fn main() {
    let shared_state = Arc::new(Mutex::new(RobotState {
        camera_image: None,
        lidar_data: Vec::new(),
        wheel_speeds: [0.0; 4],
    }));

    let command_state = shared_state.clone();
    
    // Spawn WebSocket Server EARLY so UI can connect even if Webots isn't ready
    tokio::spawn(async move {
        let listener = TcpListener::bind("127.0.0.1:9001").await.unwrap();
        println!("WebSocket server listening on 127.0.0.1:9001");

        while let Ok((stream, _)) = listener.accept().await {
            let state = command_state.clone();
            tokio::spawn(async move {
                let mut ws_stream = accept_async(stream).await.unwrap();
                println!("New connection established");

                loop {
                    tokio::select! {
                        msg = ws_stream.next() => {
                            if let Some(Ok(tokio_tungstenite::tungstenite::Message::Text(text))) = msg {
                                if let Ok(cmd) = serde_json::from_str::<ControlCommand>(&text) {
                                    let mut s = state.lock().await;
                                    s.wheel_speeds = cmd.wheel_speeds;
                                }
                            } else {
                                break;
                            }
                        }
                        _ = tokio::time::sleep(tokio::time::Duration::from_millis(32)) => {
                            let s = state.lock().await;
                            let json = serde_json::to_string(&*s).unwrap();
                            drop(s); // Release lock before sending
                            if ws_stream.send(tokio_tungstenite::tungstenite::Message::Text(json)).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
    });

    println!("Waiting for Webots instance...");
    WebotsApi::init();
    let time_step = 32;

    // Attempt to get camera if it exists in the default Youbot model
    let camera = WebotsApi::get_device("camera");
    if camera != 0 {
        WebotsApi::camera_enable(camera, time_step);
    }

    let lidar = WebotsApi::get_device("lidar");
    if lidar != 0 {
        WebotsApi::lidar_enable(lidar, time_step);
        println!("LiDAR device found and enabled");
    }

    // Devices for KUKA youBot
    let wheels = [
        WebotsApi::get_device("wheel1"),
        WebotsApi::get_device("wheel2"),
        WebotsApi::get_device("wheel3"),
        WebotsApi::get_device("wheel4"),
    ];

    for wheel in wheels {
        WebotsApi::motor_set_position(wheel, f64::INFINITY);
        WebotsApi::motor_set_velocity(wheel, 0.0);
    }

    // Main Webots Loop
    while WebotsApi::step(time_step) != -1 {
        // 1. Get current command speeds and update motors
        {
            let s = shared_state.lock().await;
            for i in 0..4 {
                WebotsApi::motor_set_velocity(wheels[i], s.wheel_speeds[i]);
            }
        }

        let mut camera_image = None;
        let mut lidar_data = Vec::new();

        // 1. Get Camera Image (Process outside lock)
        if camera != 0 {
            let (w, h, img_ptr) = WebotsApi::camera_get_image(camera);
            if !img_ptr.is_null() {
                let size = (w * h * 4) as usize; // BGRA
                let img_data = unsafe { std::slice::from_raw_parts(img_ptr, size) };
                
                let mut rgb_data = Vec::with_capacity((w * h * 3) as usize);
                for chunk in img_data.chunks_exact(4) {
                    rgb_data.push(chunk[2]); // R
                    rgb_data.push(chunk[1]); // G
                    rgb_data.push(chunk[0]); // B
                }

                let mut jpeg_data = Vec::new();
                let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_data, 30);
                if let Ok(_) = encoder.encode(&rgb_data, w as u32, h as u32, image::ExtendedColorType::Rgb8) {
                    let encoded = general_purpose::STANDARD.encode(jpeg_data);
                    camera_image = Some(encoded);
                } else {
                    eprintln!("Failed to encode JPEG");
                }
            }
        }

        // 2. Get LiDAR Data
        if lidar != 0 {
            let (res, layers, lidar_ptr) = WebotsApi::lidar_get_data(lidar);
            if !lidar_ptr.is_null() {
                let size = (res * layers) as usize;
                let data = unsafe { std::slice::from_raw_parts(lidar_ptr, size) };
                lidar_data = data.to_vec();
            }
        }

        // 3. Update shared state with new sensor data
        {
            let mut s = shared_state.lock().await;
            s.camera_image = camera_image;
            s.lidar_data = lidar_data;
        }
    }

    WebotsApi::cleanup();
}
