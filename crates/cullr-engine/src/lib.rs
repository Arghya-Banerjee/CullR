//! Background scheduling, image caches and filesystem operations.
//!
//! Commands must never block their caller. The UI consumes events through channels.
