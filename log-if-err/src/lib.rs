// Copyright (c) Ted Kaplan. All Rights Reserved.
// SPDX-License-Identifier: MIT

//! Drop-in replacements for `let _ =` patterns that log errors instead of
//! silently swallowing them.
//!
//! # The Problem
//!
//! `let _ = expr;` is the standard Rust way to discard a `Result`, but it
//! hides failures completely. In production code, this means errors vanish
//! without a trace — no log, no metric, no way to know something went wrong.
//!
//! This crate provides four macros that are mechanical replacements:
//!
//! | Before | After | When to use |
//! |--------|-------|-------------|
//! | `let _ = expr;` | `log_if_err!(expr);` | Most cases (logs at WARN) |
//! | `let _ = expr;` | `log_if_err!(expr, "context");` | With explanation |
//! | `let _ = expr;` | `critical_if_err!(expr, "context");` | Safety-critical operations |
//! | `let _ = expr;` | `debug_if_err!(expr, "context");` | Expected/acceptable failures |
//! | `let _ = writeln!(dst, ...);` | `write_metric!(dst, ...);` | Metrics/file write drops |
//!
//! All macros include the source location (`file!()` + `line!()`) in the log
//! output, so you can find the callsite without a stack trace.
//!
//! # Quick Start
//!
//! ```rust
//! use log_if_err::{log_if_err, critical_if_err, debug_if_err};
//!
//! fn send_notification() -> Result<(), String> { Ok(()) }
//! fn cleanup_temp() -> Result<(), String> { Err("already gone".into()) }
//! fn send_shutdown_signal() -> Result<(), String> { Ok(()) }
//!
//! // Instead of: let _ = send_notification();
//! log_if_err!(send_notification(), "push notification");
//!
//! // Expected failure — log at DEBUG, not WARN
//! debug_if_err!(cleanup_temp(), "temp file cleanup");
//!
//! // Safety-critical — log at ERROR
//! critical_if_err!(send_shutdown_signal(), "graceful shutdown");
//! ```

/// Log a warning if the expression returns `Err`, otherwise discard the `Ok` value.
///
/// Drop-in replacement for `let _ = expr;` where `expr: Result<T, E>`.
///
/// # Examples
///
/// ```rust
/// use log_if_err::log_if_err;
///
/// fn might_fail() -> Result<(), String> { Ok(()) }
///
/// // Without context:
/// log_if_err!(might_fail());
///
/// // With context:
/// log_if_err!(might_fail(), "updating user preferences");
/// ```
#[macro_export]
macro_rules! log_if_err {
    ($expr:expr) => {
        if let Err(e) = $expr {
            ::tracing::warn!(
                error = %e,
                location = concat!(file!(), ":", line!()),
                "Operation failed (was silent)"
            );
        }
    };
    ($expr:expr, $context:expr) => {
        if let Err(e) = $expr {
            ::tracing::warn!(
                error = %e,
                context = $context,
                location = concat!(file!(), ":", line!()),
                "Operation failed (was silent)"
            );
        }
    };
}

/// Log an ERROR if the expression returns `Err`.
///
/// For safety-critical operations where silent failure is unacceptable —
/// shutdown signals, health checks, safety rail enforcement.
///
/// Drop-in replacement for `let _ = critical_tx.send(());` and similar.
///
/// # Examples
///
/// ```rust
/// use log_if_err::critical_if_err;
///
/// fn send_shutdown() -> Result<(), String> { Ok(()) }
///
/// critical_if_err!(send_shutdown(), "graceful shutdown signal");
/// ```
#[macro_export]
macro_rules! critical_if_err {
    ($expr:expr, $context:expr) => {
        if let Err(e) = $expr {
            ::tracing::error!(
                error = %e,
                context = $context,
                location = concat!(file!(), ":", line!()),
                "CRITICAL operation failed (was silent)"
            );
        }
    };
}

/// Write a formatted line to a sink, logging a warning on failure instead of silently dropping it.
///
/// Drop-in replacement for `let _ = writeln!(dst, ...)` — same syntax as `writeln!`
/// but logs at WARN if the write fails.
///
/// # Examples
///
/// ```rust
/// use log_if_err::write_metric;
/// use std::io::Write;
///
/// let mut buf = Vec::new();
/// write_metric!(buf, "request_count{{route=\"/api\"}} {}", 42);
/// assert!(String::from_utf8(buf).unwrap().contains("42"));
/// ```
#[macro_export]
macro_rules! write_metric {
    ($dst:expr, $($arg:tt)*) => {
        if let Err(e) = writeln!($dst, $($arg)*) {
            ::tracing::warn!(
                error = %e,
                location = concat!(file!(), ":", line!()),
                "Write failed (was silent)"
            );
        }
    };
}

/// Discard a `Result` value while logging at DEBUG level if it fails.
///
/// For cases where failure is genuinely expected and acceptable (e.g.,
/// cleanup operations, best-effort notifications), but you still want
/// observability when it happens.
///
/// # Examples
///
/// ```rust
/// use log_if_err::debug_if_err;
///
/// fn cleanup() -> Result<(), String> { Err("file not found".into()) }
///
/// debug_if_err!(cleanup(), "temp file cleanup");
/// ```
#[macro_export]
macro_rules! debug_if_err {
    ($expr:expr, $context:expr) => {
        if let Err(e) = $expr {
            ::tracing::debug!(
                error = %e,
                context = $context,
                location = concat!(file!(), ":", line!()),
                "Operation failed (expected, was silent)"
            );
        }
    };
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    #[test]
    fn log_if_err_ok() {
        let result: Result<i32, String> = Ok(42);
        log_if_err!(result);
    }

    #[test]
    fn log_if_err_err() {
        let result: Result<i32, String> = Err("test error".into());
        log_if_err!(result);
    }

    #[test]
    fn log_if_err_with_context() {
        let result: Result<(), String> = Err("db failed".into());
        log_if_err!(result, "updating user prefs");
    }

    #[test]
    fn critical_if_err_ok() {
        let result: Result<(), String> = Ok(());
        critical_if_err!(result, "shutdown signal");
    }

    #[test]
    fn critical_if_err_err() {
        let result: Result<(), String> = Err("channel closed".into());
        critical_if_err!(result, "shutdown signal");
    }

    #[test]
    fn write_metric_success() {
        let mut buf = Vec::new();
        write_metric!(buf, "request_count {}", 42);
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("42"));
    }

    #[test]
    fn write_metric_with_labels() {
        let mut buf = Vec::new();
        write_metric!(buf, "http_requests{{method=\"{}\"}} {}", "GET", 100);
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("GET"));
        assert!(output.contains("100"));
    }

    #[test]
    fn debug_if_err_ok() {
        let result: Result<(), String> = Ok(());
        debug_if_err!(result, "cleanup");
    }

    #[test]
    fn debug_if_err_err() {
        let result: Result<(), String> = Err("file not found".into());
        debug_if_err!(result, "cleanup");
    }

    #[test]
    fn macros_work_with_std_io_error() {
        let result: Result<(), std::io::Error> =
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "gone"));
        log_if_err!(result, "file operation");
    }

    #[test]
    fn macros_work_with_channel_send() {
        let (tx, _rx) = std::sync::mpsc::channel::<()>();
        drop(_rx);
        critical_if_err!(tx.send(()), "channel send");
    }

    #[test]
    fn macros_in_if_block() {
        if true {
            log_if_err!(Ok::<(), String>(()));
        }
    }

    #[test]
    fn macro_with_complex_expression() {
        fn fallible(x: i32) -> Result<i32, String> {
            if x > 0 { Ok(x) } else { Err("negative".into()) }
        }
        log_if_err!(fallible(1));
        log_if_err!(fallible(-1), "expected failure");
    }
}
