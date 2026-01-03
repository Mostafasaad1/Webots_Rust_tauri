mod webots_api;
use webots_api::WebotsApi;
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use futures_util::{StreamExt, SinkExt};
use std::sync::Arc;
use tokio::sync::Mutex;
use serde::{Serialize, Deserialize};
use std::collections::HashMap;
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
    WebotsApi::init();
    let time_step = 32;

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

    let camera = WebotsApi::get_device("camera");
    WebotsApi::camera_enable(camera, time_step);

    let lidar = WebotsApi::get_device("lidar");
    WebotsApi::lidar_enable(lidar, time_step);

    let shared_state = Arc::new(Mutex::new(RobotState {
        camera_image: None,
        lidar_data: Vec::new(),
        wheel_speeds: [0.0; 4],
    }));

    let command_state = shared_state.clone();
    
    // Spawn WebSocket Server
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
                        _ = tokio::time::sleep(tokio::time::Duration::from_millis(50)) => {
                            let s = state.lock().await;
                            let json = serde_json::to_string(&*s).unwrap();
                            if ws_stream.send(tokio_tungstenite::tungstenite::Message::Text(json)).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
    });

    // Main Webots Loop
    while WebotsApi::step(time_step) != -1 {
        let mut state = shared_state.lock().await;
        
        // Update wheel speeds from command
        for i in 0..4 {
            WebotsApi::motor_set_velocity(wheels[i], state.wheel_speeds[i]);
        }

        // Get Camera Image
        let (w, h, img_ptr) = WebotsApi::camera_get_image(camera);
        if !img_ptr.is_null() {
            let size = (w * h * 4) as usize; // BGRA
            let img_data = unsafe { std::slice::from_raw_parts(img_ptr, size) };
            state.camera_image = Some(general_purpose::STANDARD.encode(img_data));
        }

        // Get LiDAR Data
        let (res, layers, lidar_ptr) = WebotsApi::lidar_get_data(lidar);
        if !lidar_ptr.is_null() {
            let size = (res * layers) as usize;
            let lidar_data = unsafe { std::slice::from_raw_parts(lidar_ptr, size) };
            state.lidar_data = lidar_data.to_vec();
        }
    }

    WebotsApi::cleanup();
}