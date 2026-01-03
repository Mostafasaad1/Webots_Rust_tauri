use std::sync::Arc;
use tokio::sync::Mutex;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use futures_util::{StreamExt, SinkExt};
use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RobotState {
    pub position: (f64, f64, f64),
    pub rotation: (f64, f64, f64, f64),
    pub wheel_speeds: (f64, f64),
    pub sensors: HashMap<String, f64>,
    pub camera_image: Option<Vec<u8>>,
    pub lidar_points: Option<Vec<(f64, f64, f64)>>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ControlCommand {
    pub linear_velocity: f64,
    pub angular_velocity: f64,
    pub reset: bool,
}

pub struct WebotsController {
    state: Arc<Mutex<RobotState>>,
    command_tx: tokio::sync::mpsc::Sender<ControlCommand>,
}

impl WebotsController {
    pub fn new() -> Self {
        let (tx, mut rx) = tokio::sync::mpsc::channel(100);
        let state = Arc::new(Mutex::new(RobotState {
            position: (0.0, 0.0, 0.0),
            rotation: (0.0, 0.0, 0.0, 1.0),
            wheel_speeds: (0.0, 0.0),
            sensors: HashMap::new(),
            camera_image: None,
            lidar_points: None,
        }));

        let state_clone = state.clone();
        tokio::spawn(async move {
            Self::websocket_server(state_clone, &mut rx).await;
        });

        Self {
            state,
            command_tx: tx,
        }
    }

    async fn websocket_server(
        state: Arc<Mutex<RobotState>>,
        command_rx: &mut tokio::sync::mpsc::Receiver<ControlCommand>,
    ) {
        use tokio::net::{TcpListener, TcpStream};
        use tokio_tungstenite::accept_async;

        let listener = TcpListener::bind("127.0.0.1:9001").await.unwrap();
        println!("WebSocket server listening on 127.0.0.1:9001");

        while let Ok((stream, _)) = listener.accept().await {
            let state = state.clone();
            let mut command_rx = command_rx.resubscribe();
            
            tokio::spawn(async move {
                let ws_stream = accept_async(stream).await.unwrap();
                let (mut ws_sender, mut ws_receiver) = ws_stream.split();

                let state_task = {
                    let state = state.clone();
                    tokio::spawn(async move {
                        loop {
                            let state_data = state.lock().await;
                            let json = serde_json::to_string(&*state_data).unwrap();
                            drop(state_data);
                            
                            if ws_sender.send(Message::Text(json)).await.is_err() {
                                break;
                            }
                            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                        }
                    })
                };

                while let Some(msg) = ws_receiver.next().await {
                    if let Ok(Message::Text(text)) = msg {
                        if let Ok(command) = serde_json::from_str::<ControlCommand>(&text) {
                            let mut state = state.lock().await;
                            if command.reset {
                                state.position = (0.0, 0.0, 0.0);
                                state.rotation = (0.0, 0.0, 0.0, 1.0);
                                state.wheel_speeds = (0.0, 0.0);
                            }
                            drop(state);
                        }
                    }
                }

                state_task.abort();
            });
        }
    }

    pub async fn update_state(&self, new_state: RobotState) {
        let mut state = self.state.lock().await;
        *state = new_state;
    }

    pub async fn get_state(&self) -> RobotState {
        self.state.lock().await.clone()
    }

    pub async fn send_command(&self, command: ControlCommand) {
        let _ = self.command_tx.send(command).await;
    }
}

impl Default for WebotsController {
    fn default() -> Self {
        Self::new()
    }
}