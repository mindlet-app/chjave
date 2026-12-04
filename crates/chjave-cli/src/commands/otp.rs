//! `chjave otp`: the two-factor code of an entry, and how long it lasts.
//!
//! The bar is frozen at the instant it is printed: the command returns at
//! once. In a pipe the code comes out alone, without space or bar.

use chjave_core::otp::Totp;
use serde::Serialize;

use super::{copied_line, copy, grouped};
use crate::cli::OtpArgs;
use crate::context::Ctx;
use crate::exit::{Exit, Failure, Outcome};
use crate::style::{Line, gauge};

#[derive(Serialize)]
struct CodeJson<'a> {
    path: &'a str,
    code: &'a str,
    /// Seconds before the code changes.
    expires_in: u64,
    /// How long each code lives, in seconds.
    period: u64,
}

pub fn run(ctx: &Ctx, args: &OtpArgs) -> Outcome {
    let m = &ctx.m;
    let store = ctx.store()?;
    let secret = store.read(&args.path)?;
    ctx.remember(&args.path, secret.has_otp(), true);

    let uri = secret.otp_uri.as_deref().ok_or_else(|| Failure::NoOtp {
        path: args.path.clone(),
    })?;
    let code = Totp::from_uri(uri)?.code_at(ctx.clock.now());

    if args.clip {
        copy(ctx, &code.code)?;
        ctx.err.line(copied_line(
            m.otp_copied(&args.path),
            m.it_changes_in(code.remaining),
        ));
    } else if ctx.json {
        ctx.print_json(&CodeJson {
            path: &args.path,
            code: &code.code,
            expires_in: code.remaining,
            period: code.period,
        });
    } else if !ctx.out.is_terminal() {
        ctx.out.raw(&code.code);
    } else {
        let left = code.remaining as f64 / code.period as f64;
        ctx.out.line(
            Line::new()
                .strong(grouped(&code.code))
                .text("   ")
                .join(gauge(left, 20))
                .dim(format!("  {}", m.changes_in(code.remaining))),
        );
    }
    Ok(Exit::Ok)
}
