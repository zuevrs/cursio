//! The line that a pane is started with for an agent's Thread and the card of the agent agree on what is the agent's own program and what is a custom one: `Workspace` reads the line, the card (`vendors`)
//! names the binaries.

#[cfg(feature = "gui")]
#[test]
fn product_adapter_and_custom_acp_after_dash_dash_agree() {
    for &product in crate::sessions::Product::all() {
        let chat = product.chat(Some("sess-1")).expect("chat command");
        assert_eq!(
            crate::workspace::Workspace::custom_acp_after_dash_dash_for_test(&chat),
            None,
            "Product::adapter and custom_acp_after_dash_dash drifted for {product:?}"
        );
        for &bin in product.spec().binaries {
            assert_eq!(
                crate::workspace::Workspace::custom_acp_after_dash_dash_for_test(&format!(
                    "\"$CURSIO_BIN\" acp -- {bin}"
                )),
                None,
                "binary {bin:?} of {product:?} must not be treated as custom ACP"
            );
        }
    }
}
