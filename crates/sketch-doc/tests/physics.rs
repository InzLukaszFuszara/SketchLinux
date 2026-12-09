// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runner of the `@mujoco` scenarios of `features/` (physics/scenarios.rs). MuJoCo is linked
//! on Linux only; elsewhere the runner has nothing to run.
#![allow(missing_docs)]

#[cfg(target_os = "linux")]
#[path = "physics/scenarios.rs"]
mod scenarios;

fn main() {
    #[cfg(target_os = "linux")]
    scenarios::main();
}
