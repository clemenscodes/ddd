#![no_std]

extern crate alloc;

pub mod adapter;
pub mod aggregate_root;
pub mod anti_corruption_layer;
pub mod application_service;
pub mod bounded_context;
pub mod change;
pub mod command;
pub mod dispatch;
pub mod domain;
pub mod entity;
pub mod event;
pub mod factory;
pub mod identifier;
pub mod layer;
pub mod model;
pub mod policy;
pub mod port;
pub mod presentation;
pub mod projection;
pub mod query;
pub mod read_model;
pub mod repository;
pub mod saga;
pub mod service;
pub mod shared_kernel;
pub mod specification;
pub mod value_object;
pub mod view;
pub mod work_unit;
