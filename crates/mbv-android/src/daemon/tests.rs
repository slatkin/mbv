//! Host tests of the daemon host: the status wire shape and lifecycle safety.

use std::cell::Cell;

use mbv_daemon::DaemonShutdown;

use super::{DaemonHost, DaemonStatus, Launched, StartSpec, active_services};

/// The paths one `startDaemon` call carries.
fn spec() -> StartSpec {
    StartSpec {
        config_dir: "/data/user/0/io.github.slatkin.mbv/files/config".to_string(),
        state_dir: "/data/user/0/io.github.slatkin.mbv/files/state".to_string(),
        cache_dir: "/data/user/0/io.github.slatkin.mbv/cache".to_string(),
        runtime_dir: "/data/user/0/io.github.slatkin.mbv/files/run".to_string(),
        mpv_socket: "/data/user/0/io.github.slatkin.mbv/files/mpv.sock".to_string(),
        ca_bundle: "/data/user/0/io.github.slatkin.mbv/files/cacerts.pem".to_string(),
    }
}

/// A started daemon whose thread ends at once: the lifecycle without mbvd.
fn launched() -> Launched {
    Launched {
        status: DaemonStatus {
            listen: "0.0.0.0:9876".to_string(),
            running: true,
            services: vec!["emby".to_string()],
        },
        shutdown: DaemonShutdown::new(),
        artwork: None,
        thread: std::thread::spawn(|| {}),
    }
}

#[test]
fn status_json_is_the_kotlin_shape() {
    let status = DaemonStatus {
        listen: "0.0.0.0:9876".to_string(),
        running: true,
        services: vec!["emby".to_string(), "subsonic".to_string()],
    };
    assert_eq!(
        status.to_json(),
        r#"{"listen":"0.0.0.0:9876","running":true,"services":["emby","subsonic"]}"#
    );
}

#[test]
fn status_json_of_a_stopped_host_names_no_service() {
    assert_eq!(
        DaemonStatus::stopped().to_json(),
        r#"{"listen":"","running":false,"services":[]}"#
    );
}

#[test]
fn active_services_name_each_configured_service() {
    let mut config = mbv_config::Config::default();
    assert_eq!(active_services(&config), Vec::<String>::new());
    config.audiobookshelf_setup = Some(mbv_config::AudiobookshelfSetup::default());
    config.subsonic_setup = Some(mbv_config::SubsonicSetup::default());
    assert_eq!(
        active_services(&config),
        vec!["audiobookshelf".to_string(), "subsonic".to_string()]
    );
}

#[test]
fn second_start_reports_the_running_daemon_without_restarting_it() {
    let host = DaemonHost::new();
    let env_writes = Cell::new(0);
    let launches = Cell::new(0);
    let apply_env = |_spec: &StartSpec| env_writes.set(env_writes.get() + 1);
    let launch = |_spec: &StartSpec| {
        launches.set(launches.get() + 1);
        Ok(launched())
    };
    let first = host
        .start_with(&spec(), apply_env, launch)
        .expect("the injected launch cannot fail");
    let second = host
        .start_with(&spec(), apply_env, launch)
        .expect("a second start reports the running daemon");
    assert_eq!(first, second);
    assert_eq!(launches.get(), 1);
    assert_eq!(env_writes.get(), 1);
}

#[test]
fn stop_twice_leaves_the_host_stopped() {
    let host = DaemonHost::new();
    assert!(!host.stop().running);
    host.start_with(&spec(), |_| {}, |_| Ok(launched()))
        .expect("the injected launch cannot fail");
    let first = host.stop();
    let second = host.stop();
    assert!(!first.running);
    assert_eq!(first, second);
    assert_eq!(second, host.status());
}
