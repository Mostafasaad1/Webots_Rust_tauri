use webots_controller::{WebotsController, RobotState, ControlCommand};
use std::sync::Arc;
use tokio::sync::Mutex;

#[no_mangle]
pub extern "C" fn create_controller() -> *mut WebotsController {
    let controller = WebotsController::new();
    Box::into_raw(Box::new(controller))
}

#[no_mangle]
pub extern "C" fn update_robot_state(controller: *mut WebotsController, x: f64, y: f64, z: f64, 
                                    rx: f64, ry: f64, rz: f64, rw: f64,
                                    left_speed: f64, right_speed: f64) {
    if controller.is_null() {
        return;
    }
    
    let controller = unsafe { &*controller };
    let state = RobotState {
        position: (x, y, z),
        rotation: (rx, ry, rz, rw),
        wheel_speeds: (left_speed, right_speed),
        sensors: std::collections::HashMap::new(),
        camera_image: None,
        lidar_points: None,
    };
    
    tokio::spawn(async move {
        controller.update_state(state).await;
    });
}

#[no_mangle]
pub extern "C" fn send_movement_command(controller: *mut WebotsController, linear: f64, angular: f64) {
    if controller.is_null() {
        return;
    }
    
    let controller = unsafe { &*controller };
    let command = ControlCommand {
        linear_velocity: linear,
        angular_velocity: angular,
        reset: false,
    };
    
    tokio::spawn(async move {
        controller.send_command(command).await;
    });
}

#[no_mangle]
pub extern "C" fn destroy_controller(controller: *mut WebotsController) {
    if !controller.is_null() {
        unsafe {
            drop(Box::from_raw(controller));
        }
    }
}