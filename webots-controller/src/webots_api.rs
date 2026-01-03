use std::os::raw::{c_char, c_int, c_double};

#[link(name = "Controller", kind = "dylib")]
extern "C" {
    pub fn wb_robot_init() -> c_int;
    pub fn wb_robot_step(duration: c_int) -> c_int;
    pub fn wb_robot_cleanup();
    pub fn wb_robot_get_device(name: *const c_char) -> usize;
    
    // Motor
    pub fn wb_motor_set_position(motor: usize, position: c_double);
    pub fn wb_motor_set_velocity(motor: usize, velocity: c_double);
    
    // Camera
    pub fn wb_camera_enable(camera: usize, sampling_period: c_int);
    pub fn wb_camera_get_image(camera: usize) -> *const u8;
    pub fn wb_camera_get_width(camera: usize) -> c_int;
    pub fn wb_camera_get_height(camera: usize) -> c_int;
    
    // LiDAR
    pub fn wb_lidar_enable(lidar: usize, sampling_period: c_int);
    pub fn wb_lidar_get_range_image(lidar: usize) -> *const f32;
    pub fn wb_lidar_get_horizontal_resolution(lidar: usize) -> c_int;
    pub fn wb_lidar_get_number_of_layers(lidar: usize) -> c_int;
}

pub struct WebotsApi;

impl WebotsApi {
    pub fn init() {
        unsafe { wb_robot_init() };
    }

    pub fn step(duration: i32) -> i32 {
        unsafe { wb_robot_step(duration as c_int) as i32 }
    }

    pub fn cleanup() {
        unsafe { wb_robot_cleanup() };
    }

    pub fn get_device(name: &str) -> usize {
        let c_name = std::ffi::CString::new(name).unwrap();
        unsafe { wb_robot_get_device(c_name.as_ptr()) }
    }

    pub fn motor_set_velocity(motor: usize, velocity: f64) {
        unsafe { wb_motor_set_velocity(motor, velocity as c_double) };
    }

    pub fn motor_set_position(motor: usize, position: f64) {
        unsafe { wb_motor_set_position(motor, position as c_double) };
    }

    pub fn camera_enable(camera: usize, period: i32) {
        unsafe { wb_camera_enable(camera, period as c_int) };
    }

    pub fn camera_get_image(camera: usize) -> (i32, i32, *const u8) {
        unsafe {
            let w = wb_camera_get_width(camera);
            let h = wb_camera_get_height(camera);
            let img = wb_camera_get_image(camera);
            (w as i32, h as i32, img)
        }
    }

    pub fn lidar_enable(lidar: usize, period: i32) {
        unsafe { wb_lidar_enable(lidar, period as c_int) };
    }

    pub fn lidar_get_data(lidar: usize) -> (i32, i32, *const f32) {
        unsafe {
            let res = wb_lidar_get_horizontal_resolution(lidar);
            let layers = wb_lidar_get_number_of_layers(lidar);
            let data = wb_lidar_get_range_image(lidar);
            (res as i32, layers as i32, data)
        }
    }
}