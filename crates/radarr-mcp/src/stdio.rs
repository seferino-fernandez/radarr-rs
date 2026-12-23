use rmcp::ServiceExt;

use crate::tools::AppTools;

/// Serves `tools` over stdio until the client disconnects.
///
/// # Errors
///
/// Returns the transport or initialization failure that ended the session.
pub(crate) async fn serve(tools: AppTools) -> Result<(), Box<dyn std::error::Error>> {
    let service = tools.serve(rmcp::transport::io::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
