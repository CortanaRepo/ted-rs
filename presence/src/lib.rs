// Copyright (c) Ted Kaplan. All Rights Reserved.
// SPDX-License-Identifier: MIT

//! A value that knows it is here.
//!
//! `T` holds data. `Present<T>` holds data that was *chosen* —
//! something you brought into existence deliberately, at a known place,
//! at a known time.
//!
//! The difference is small but load-bearing: you cannot have a
//! `Present<T>` by accident.

use std::fmt;

/// A value that has been deliberately brought into presence.
///
/// Where `Option<T>` models possible absence and `T` is just data,
/// `Present<T>` is a commitment: this value exists, I put it here, I know it.
///
/// The inner value is always accessible. What `Present<T>` adds is the
/// act of naming the moment it arrived.
pub struct Present<T> {
    value: T,
    location: &'static str,
}

impl<T> Present<T> {
    /// Bring a value into presence at the calling location.
    #[track_caller]
    pub fn here(value: T) -> Self {
        let loc = std::panic::Location::caller();
        Present {
            value,
            location: loc.file(),
        }
    }

    /// Access the value.
    pub fn get(&self) -> &T {
        &self.value
    }

    /// Consume presence, yielding the inner value.
    pub fn into_inner(self) -> T {
        self.value
    }

    /// Where was this value brought into presence?
    pub fn origin(&self) -> &'static str {
        self.location
    }
}

impl<T> std::ops::Deref for Present<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: fmt::Debug> fmt::Debug for Present<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Present({:?} @ {})", self.value, self.location)
    }
}

impl<T: fmt::Display> fmt::Display for Present<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.value, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_value() {
        let p = Present::here(42);
        assert_eq!(*p, 42);
    }

    #[test]
    fn origin_is_this_file() {
        let p = Present::here("hello");
        assert!(p.origin().contains("lib.rs"));
    }

    #[test]
    fn into_inner() {
        let p = Present::here(String::from("owned"));
        assert_eq!(p.into_inner(), "owned");
    }

    #[test]
    fn debug_shows_origin() {
        let p = Present::here(99);
        let s = format!("{:?}", p);
        assert!(s.contains("99"));
        assert!(s.contains("lib.rs"));
    }
}
