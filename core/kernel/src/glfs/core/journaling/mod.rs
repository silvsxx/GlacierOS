//! Journaling module for GLFS
//! Provides crash recovery and metadata consistency.

pub mod journal;

pub use journal::*;