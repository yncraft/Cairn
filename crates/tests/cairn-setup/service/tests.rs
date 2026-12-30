// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{StopRequest, deletion_result, stop_request};

#[test]
fn the_service_stop_and_delete_outcomes_follow_status_codes() {
    assert!(matches!(
        stop_request(Ok(())),
        StopRequest::WaitForStop { resend: false }
    ));
    assert!(matches!(
        stop_request(Err(1061)),
        StopRequest::WaitForStop { resend: true }
    ));
    assert!(matches!(
        stop_request(Err(1062)),
        StopRequest::AlreadyStopped
    ));
    assert!(matches!(
        stop_request(Err(1060)),
        StopRequest::AlreadyStopped
    ));
    assert!(matches!(stop_request(Err(5)), StopRequest::Failed(5)));

    assert_eq!(deletion_result(Ok(())), Ok(()));
    assert_eq!(deletion_result(Err(1060)), Ok(()));
    assert_eq!(
        deletion_result(Err(1072)),
        Err("service removal is pending a restart".to_string())
    );
    assert_eq!(
        deletion_result(Err(5)),
        Err("DeleteService failed: 5".to_string())
    );
}
#[test]
fn resend_error_after_clears_on_success_and_benign_codes() {
    use super::resend_error_after;
    assert_eq!(resend_error_after(Ok(())), None);
    assert_eq!(
        resend_error_after(Err(super::ERROR_SERVICE_NOT_ACTIVE)),
        None
    );
    assert_eq!(
        resend_error_after(Err(super::ERROR_SERVICE_DOES_NOT_EXIST)),
        None
    );
    assert_eq!(resend_error_after(Err(5)), Some(5));
    assert_eq!(
        resend_error_after(Err(super::ERROR_SERVICE_CANNOT_ACCEPT_CTRL)),
        Some(super::ERROR_SERVICE_CANNOT_ACCEPT_CTRL)
    );
}
