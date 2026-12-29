//! Minecraft Bedrock instance support.

/// Detects Minecraft Bedrock and creates or removes the managed instance.
pub async fn ensure_bedrock_instance() -> crate::Result<()> {
    crate::state::instances::commands::ensure_bedrock_instance().await
}
