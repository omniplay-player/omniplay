//! Linux sandbox of the YouTube solver child process (Y-JSC-ISOLATE, decision
//! 201 section 2.3). [`enter`] runs in the child before it reads its first input
//! line. After it, the process cannot open files, connect or create sockets,
//! start new processes, or trace others. Open pipes (stdin, stdout, stderr) keep
//! working.
//!
//! Order of the steps (each step names itself in the error):
//! 1. `no_new_privs`.
//! 2. rlimits: address space 2 GiB, CPU 60 s, file size 0, core dump 0.
//! 3. Landlock: every file system access is handled and no rule is added, so
//!    none is allowed. With Landlock ABI 4 or newer, TCP bind and connect are
//!    handled too. A kernel without Landlock fails this step. There is no
//!    fallback without the sandbox.
//! 4. seccomp: the listed system calls return `EPERM`; `clone` is allowed only
//!    with `CLONE_THREAD` (the preprocessing thread); `clone3` returns `ENOSYS`,
//!    so glibc uses `clone`. The filter applies to all threads.

use std::collections::BTreeMap;

use landlock::{Access, AccessFs, AccessNet, ABI, Ruleset, RulesetAttr, RulesetStatus};
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, TargetArch, apply_filter_all_threads,
};

/// Address space limit of the child. 2 GiB: the preprocessing thread stack (64 MiB), the engine
/// (512 MiB at most) and the mapped program take about 1 GiB of address space. The memory limits
/// of the engine (512 MiB, 64 MiB per call, REQ-YT-003) stay the real limits.
pub const LIMIT_AS: u64 = 2 << 30;
/// CPU time limit of the child, in seconds.
pub const LIMIT_CPU_SECS: u64 = 60;

/// Enters the sandbox. The error names the step that failed.
pub fn enter() -> Result<(), &'static str> {
    no_new_privs()?;
    rlimits()?;
    landlock()?;
    seccomp()
}

fn no_new_privs() -> Result<(), &'static str> {
    // SAFETY: prctl with integer arguments only.
    let r = unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) };
    if r == 0 { Ok(()) } else { Err("no_new_privs") }
}

fn rlimits() -> Result<(), &'static str> {
    let set = |res, v: u64, name| {
        let l = libc::rlimit { rlim_cur: v as libc::rlim_t, rlim_max: v as libc::rlim_t };
        // SAFETY: `l` is a valid rlimit.
        if unsafe { libc::setrlimit(res, &l) } == 0 { Ok(()) } else { Err(name) }
    };
    set(libc::RLIMIT_AS, LIMIT_AS, "rlimit_as")?;
    set(libc::RLIMIT_CPU, LIMIT_CPU_SECS, "rlimit_cpu")?;
    set(libc::RLIMIT_FSIZE, 0, "rlimit_fsize")?;
    set(libc::RLIMIT_CORE, 0, "rlimit_core")
}

fn landlock() -> Result<(), &'static str> {
    // Best effort for the access kinds a kernel does not know, but never "not
    // enforced": the file system part is in every Landlock kernel.
    let status = Ruleset::default()
        .handle_access(AccessFs::from_all(ABI::V5))
        .and_then(|r| r.handle_access(AccessNet::from_all(ABI::V4)))
        .and_then(|r| r.create())
        .and_then(|r| r.restrict_self())
        .map_err(|_| "landlock")?;
    if status.ruleset == RulesetStatus::NotEnforced {
        return Err("landlock_not_supported");
    }
    Ok(())
}

/// System calls that return `EPERM`.
fn denied() -> Vec<i64> {
    let mut v = vec![
        libc::SYS_socket,
        libc::SYS_socketpair,
        libc::SYS_connect,
        libc::SYS_bind,
        libc::SYS_execve,
        libc::SYS_execveat,
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_open_by_handle_at,
        libc::SYS_mount,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_kexec_load,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_io_uring_setup,
    ];
    // These two exist only on x86_64; elsewhere `fork` is a `clone` call.
    #[cfg(target_arch = "x86_64")]
    v.extend([libc::SYS_fork, libc::SYS_vfork]);
    v
}

fn seccomp() -> Result<(), &'static str> {
    let arch = TargetArch::try_from(std::env::consts::ARCH).map_err(|_| "seccomp_arch")?;
    let build = |rules: BTreeMap<i64, Vec<SeccompRule>>, errno: i32| -> Result<BpfProgram, &'static str> {
        SeccompFilter::new(rules, SeccompAction::Allow, SeccompAction::Errno(errno as u32), arch)
            .and_then(BpfProgram::try_from)
            .map_err(|_| "seccomp_build")
    };
    // 1. The listed calls and `clone` without `CLONE_THREAD`: EPERM.
    let mut rules: BTreeMap<i64, Vec<SeccompRule>> =
        denied().into_iter().map(|n| (n, Vec::new())).collect();
    let no_thread = SeccompCondition::new(
        0,
        SeccompCmpArgLen::Qword,
        SeccompCmpOp::MaskedEq(libc::CLONE_THREAD as u64),
        0,
    )
    .and_then(|c| SeccompRule::new(vec![c]))
    .map_err(|_| "seccomp_build")?;
    rules.insert(libc::SYS_clone, vec![no_thread]);
    let eperm = build(rules, libc::EPERM)?;
    // 2. `clone3`: ENOSYS, so glibc falls back to `clone`.
    let enosys = build(BTreeMap::from([(libc::SYS_clone3, Vec::new())]), libc::ENOSYS)?;
    apply_filter_all_threads(&eperm).map_err(|_| "seccomp_apply")?;
    apply_filter_all_threads(&enosys).map_err(|_| "seccomp_apply")
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};

    const CHILD_ENV: &str = "OMNIPLAY_SANDBOX_TEST_CHILD";

    /// Decision 201 section 4 item 2: after `enter()` five actions fail, in
    /// this order. The parent starts this test program again as the child.
    #[test]
    fn five_actions_fail_after_enter() {
        if std::env::var_os(CHILD_ENV).is_some() {
            return child();
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let dir = std::env::temp_dir().join(format!("linux_sandbox_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "platform::linux_sandbox::tests::five_actions_fail_after_enter", "--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, format!("{port} {}", dir.display()))
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        eprintln!("{text}");
        assert!(out.status.success(), "{text} {}", String::from_utf8_lossy(&out.stderr));
        for what in ["enter ok", "read /etc/hostname: denied", "create file: denied", "connect tcp: denied", "exec /bin/true: denied", "fork: denied", "pipes still work"] {
            assert!(text.contains(what), "missing {what:?}: {text}");
        }
        assert!(!dir.join("x").exists());
        assert!(listener.accept().is_err(), "child connected");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn child() {
        let arg = std::env::var(CHILD_ENV).unwrap();
        let (port, dir) = arg.split_once(' ').unwrap();
        let (port, dir): (u16, String) = (port.parse().unwrap(), dir.to_string());
        // Everything the child needs is open or computed before `enter`.
        let mut stdout = std::io::stdout();
        super::enter().expect("enter");
        let mut say = |s: &str| {
            let _ = writeln!(stdout, "{s}");
            let _ = stdout.flush();
        };
        say("enter ok");
        let mut ok = true;
        let mut check = |name: &str, denied: bool, say: &mut dyn FnMut(&str)| {
            say(&format!("{name}: {}", if denied { "denied" } else { "ALLOWED" }));
            ok &= denied;
        };
        let r = std::fs::File::open("/etc/hostname").and_then(|mut f| f.read_to_string(&mut String::new()));
        check("read /etc/hostname", r.is_err(), &mut say);
        let r = std::fs::File::create(format!("{dir}/x"));
        check("create file", r.is_err(), &mut say);
        let r = TcpStream::connect(("127.0.0.1", port));
        check("connect tcp", r.is_err(), &mut say);
        let r = std::process::Command::new("/bin/true").status();
        check("exec /bin/true", r.is_err(), &mut say);
        // SAFETY: the test only checks that `fork` fails; on success the child exits at once.
        let pid = unsafe { libc::fork() };
        if pid == 0 {
            unsafe { libc::_exit(0) };
        }
        check("fork", pid < 0, &mut say);
        // A thread (CLONE_THREAD) still works.
        let t = std::thread::spawn(|| 7).join().unwrap();
        say(if t == 7 { "pipes still work" } else { "thread broken" });
        if !ok {
            std::process::exit(1);
        }
    }
}
