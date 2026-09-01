use anyhow::anyhow;

use super::{PassResult, collect_results};

#[tokio::test]
async fn required_pass_failure_keeps_the_quorum_fail_closed() {
    let failed = tokio::spawn(async {
        let result: anyhow::Result<PassResult> = Err(anyhow!("validator unavailable"));
        (0, result)
    });

    let error = collect_results(vec![failed], 1).await.unwrap_err();

    assert!(
        error
            .to_string()
            .contains("only 0 of 1 required passes succeeded")
    );
    assert!(error.to_string().contains("validator unavailable"));
}
