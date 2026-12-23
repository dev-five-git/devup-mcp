use super::*;

#[tool_router(router = devup_site_check_router, vis = "pub(super)")]
impl DevupServer {
    #[tool(
        output_schema = permissive_object_output_schema()
    )]
    #[doc = include_str!("../text/devup-site-check.md")]
    pub(super) async fn devup_site_check(
        &self,
        Parameters(input): Parameters<site_check::SiteCheckInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let result = site_check::run(input).await.map_err(to_mcp_error)?;
        Ok(tool_result(result))
    }
}
