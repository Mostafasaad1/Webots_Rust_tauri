mod webots_api;
use webots_api::WebotsApi;
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use futures_util::{StreamExt, SinkExt};
use std::sync::Arc;
use tokio::sync::Mutex;
use serde::{Serialize, Deserialize};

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

    // Main Webots Loop
    while WebotsApi::step(time_step) != -1 {
        // Placeholder for sensor updates and motor control
    }

    WebotsApi::cleanup();
}
