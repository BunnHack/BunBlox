//! Synthetic fixture snapshots only. Does not load or execute traps.macho.
use bunblox_core::trap_mock::{respond, Arm64State, MockCapture, PcConvention, DARWIN_SVC};

fn print_state(label: &str, state: &Arm64State) {
    println!("{label}:");
    for (index, value) in state.x.iter().enumerate() {
        println!("  x{index:02}={value:#018x}");
    }
    println!(
        "  sp={:#018x} pc={:#018x} pstate={:#018x}",
        state.sp, state.pc, state.pstate
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("M1 MOCK ONLY: synthetic snapshots; no guest execution or register capture");
    // Fixture register values from fixtures/arm64/traps.s. Addresses are synthetic,
    // not linked Mach-O virtual addresses. Other GPRs receive distinct sentinels.
    for (name, x0, x8, x16, nzcv, pc) in [
        ("_bsd_getpid", 0x100, 172, 20i64, 0, 0x1018),
        ("_mach_task_self", 0x200, 174, -28, 0x2000_0000, 0x1038),
        ("_bsd_error", 0x300, 172, 0x7fff, 0, 0x1058),
    ] {
        let mut state = Arm64State {
            x: std::array::from_fn(|index| 0xaaaa_0000_0000_0000 | index as u64),
            sp: 0x8000,
            pc,
            pstate: nzcv,
        };
        state.x[0] = x0;
        state.x[1] = x0 + 1;
        state.x[8] = x8;
        state.x[9] = nzcv;
        state.x[16] = x16 as u64;
        let trace = respond(MockCapture::new(state, PcConvention::AtSvc, DARWIN_SVC)?)?;
        println!("\n{name}: {:?}", trace.reply);
        println!(
            "svc_pc={:#x} resume_pc={:#x}",
            trace.svc_pc, trace.resume_pc
        );
        print_state("before (synthetic)", &trace.before);
        print_state("after (mock)", &trace.after);
    }
    Ok(())
}
