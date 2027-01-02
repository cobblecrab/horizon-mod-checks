//! Horizon's `native_feature_types.rs` imports two functions that its own build has under `mod_api`, and a mod's build hasn't:
//! there `mod_api` is another crate, without them. So that file finds this one instead: all of `mod_api`, with the two names.
//! What we change in that file doesn't call them. They are empty, so that a change which does call them can't be built.
pub use ::mod_api::*;

pub mod content {
    pub mod crash {
        pub use ::mod_api::content::crash::*;
        pub fn catch_in_recovery_scope() {}
        pub fn enter_engine_call() {}
    }
}
