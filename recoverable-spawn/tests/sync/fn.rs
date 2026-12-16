use super::*;

#[test]
fn test_recoverable_spawn() {
    let msg: &str = "test";
    let res: Result<(), Box<dyn Any + Send>> = RecoverableSpawn::recoverable_spawn(move || {
        panic!("{}", msg);
    });
    println!("test_recoverable_spawn handle res {res:?}");
}

#[test]
fn test_recoverable_spawn_catch() {
    let msg: &str = "test";
    let res: Result<(), Box<dyn Any + Send>> = RecoverableSpawn::recoverable_spawn_catch(
        move || {
            panic!("{}", msg);
        },
        |err: &str| {
            println!("handle error => {err}");
        },
    );
    println!("test_recoverable_spawn_catch handle res {res:?}");
}

#[test]
fn test_recoverable_spawn_catch_finally() {
    let msg: &str = "test";
    let res: Result<(), Box<dyn Any + Send>> = RecoverableSpawn::recoverable_spawn_catch_finally(
        move || {
            panic!("{}", msg);
        },
        |err: &str| {
            println!("handle error => {err}");
            panic!("{}", err);
        },
        || {
            println!("finally");
        },
    );
    println!("test_recoverable_spawn_catch_finally handle res {res:?}");
}

#[test]
fn test_sync_success_and_error_formatting() {
    let str_payload: &str = "literal panic";
    assert_eq!(
        RecoverableSpawn::spawn_error_to_string(&str_payload),
        "literal panic"
    );
    let owned_payload: String = String::from("owned panic");
    assert_eq!(
        RecoverableSpawn::spawn_error_to_string(&owned_payload),
        "owned panic"
    );
    let non_str_payload: i32 = 42;
    let formatted: String = RecoverableSpawn::spawn_error_to_string(&non_str_payload);
    assert!(!formatted.is_empty());
    let ok_catch: Result<(), Box<dyn Any + Send>> = RecoverableSpawn::recoverable_spawn_catch(
        || {},
        |_err: &str| {
            panic!("handler must not run on success");
        },
    );
    assert!(ok_catch.is_ok());
    let finally_ran: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let finally_flag: Arc<AtomicBool> = Arc::clone(&finally_ran);
    let ok_finally: Result<(), Box<dyn Any + Send>> =
        RecoverableSpawn::recoverable_spawn_catch_finally(
            || {},
            |_err: &str| {
                panic!("handler must not run on success");
            },
            move || {
                finally_flag.store(true, Ordering::SeqCst);
            },
        );
    assert!(ok_finally.is_ok());
    assert!(finally_ran.load(Ordering::SeqCst));
    let seen_non_str: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let seen_flag: Arc<AtomicBool> = Arc::clone(&seen_non_str);
    let non_str_res: Result<(), Box<dyn Any + Send>> = RecoverableSpawn::recoverable_spawn_catch(
        || {
            panic_any(99u32);
        },
        move |err: &str| {
            if !err.is_empty() {
                seen_flag.store(true, Ordering::SeqCst);
            }
        },
    );
    assert!(non_str_res.is_err());
    assert!(seen_non_str.load(Ordering::SeqCst));
    for should_panic in [false, true] {
        let catch_res: Result<(), Box<dyn Any + Send>> = RecoverableSpawn::recoverable_spawn_catch(
            move || {
                if should_panic {
                    panic!("toggle sync catch");
                }
            },
            |_err: &str| {},
        );
        assert_eq!(catch_res.is_err(), should_panic);
        let finally_res: Result<(), Box<dyn Any + Send>> =
            RecoverableSpawn::recoverable_spawn_catch_finally(
                move || {
                    if should_panic {
                        panic!("toggle sync finally");
                    }
                },
                |_err: &str| {},
                || {},
            );
        assert_eq!(finally_res.is_err(), should_panic);
    }
}
