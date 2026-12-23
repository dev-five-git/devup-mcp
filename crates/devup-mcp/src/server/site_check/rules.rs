//! Which presence of a check is a problem, and how much it matters.
//!
//! devup-access-checker says what a page has, not whether that is good:
//! `meta.canonical` present is right and `transport.mixed_content` present is
//! wrong. An id in no list here is a fact, never a pass or a problem.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Severity {
    High,
    Medium,
    Low,
}

impl Severity {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

/// Problems when the thing is there.
pub(super) const PRESENT: [(Severity, &str); 3] = [
    (
        Severity::High,
        "
indexing.meta_noindex indexing.header_noindex indexing.noindex_blocked_by_robots
content.csr_shell content.broken_internal_links content.broken_resources
accessibility.unlabeled_form_controls accessibility.unnamed_buttons accessibility.empty_links
accessibility.zoom_disabled accessibility.click_without_keyboard
accessibility.focusable_aria_hidden accessibility.aria_hidden_root
accessibility.custom_control_unfocusable accessibility.custom_control_unnamed
accessibility.video_captions_missing transport.mixed_content transport.host_variant_duplicate
transport.https_to_http_redirect transport.bot_challenge transport.redirect_hops_excess
crawling.robots_unreachable crawling.robots_blocks_resources crawling.sitemap_broken_urls
crawling.sitemap_noindex_pages crawling.sitemap_blocked_by_robots crawling.sitemap_invalid_xml
security.vulnerable_js_libraries security.cors_reflects_origin_credentials
security.insecure_form_action security.session_cookie_flags
site.failed_pages site.missing_titles meta.canonical_target_noindex
meta.canonical_target_mismatch content.img_alt_missing site.img_alt_missing_pages
structured_data.json_ld_invalid",
    ),
    (
        Severity::Medium,
        "
security.clickjacking_unprotected meta.canonical_host_mismatch meta.duplicate_tags meta.lang_locale_mismatch
meta.canonical_relative meta.canonical_fragment meta.canonical_conflict
meta.paginated_canonical_to_first meta.charset_mismatch meta.charset_not_utf8
meta.viewport_invalid meta.head_elements_in_body meta.description_same_as_title
meta.title_half_empty meta.manifest_icon_size_mismatch meta.apple_app_site_association_valid
indexing.robots_conflicting_directives indexing.unavailable_after_passed
open_graph.url_host_mismatch open_graph.type_unknown structured_data.unknown_types
structured_data.hreflang_invalid structured_data.hreflang_canonical_conflict
structured_data.website_duplicate structured_data.site_name_mismatch
structured_data.microdata_invalid content.uncrawlable_links content.fragment_route_links
content.pseudo_js_links content.img_missing_src content.hidden_text_styles content.invalid_urls
content.form_method_missing accessibility.iframe_title_missing accessibility.duplicate_ids
accessibility.table_headers_missing accessibility.autoplay_media accessibility.positive_tabindex
accessibility.obsolete_elements accessibility.vague_link_text accessibility.filename_alt
accessibility.broken_id_refs accessibility.empty_headings accessibility.autocomplete_missing
accessibility.outline_removed accessibility.invalid_aria_role accessibility.invalid_aria_attr
accessibility.role_img_unnamed accessibility.area_alt_missing accessibility.object_alt_missing
accessibility.nested_interactive accessibility.list_structure_invalid
accessibility.timed_refresh accessibility.duplicate_accesskeys
accessibility.presentation_focusable accessibility.aria_required_attr_missing
accessibility.dialog_unnamed accessibility.fieldset_legend_missing
accessibility.radio_group_ungrouped accessibility.multiple_main accessibility.markup_errors
accessibility.aria_invalid_value accessibility.aria_name_prohibited
accessibility.aria_required_children accessibility.aria_required_parent
accessibility.status_widget_unnamed accessibility.label_name_mismatch
accessibility.paste_blocked accessibility.orientation_lock accessibility.viewport_fixed_width
accessibility.onchange_navigation accessibility.onfocus_navigation
accessibility.password_autocomplete_off accessibility.identical_link_text
accessibility.aria_role_not_allowed accessibility.aria_attr_on_prohibited_element
accessibility.aria_attr_not_allowed_for_role accessibility.activedescendant_unfocusable
accessibility.combobox_pattern_invalid accessibility.empty_labels
accessibility.label_for_not_control accessibility.placeholder_only_label
accessibility.form_submit_missing accessibility.broken_fragment_links
accessibility.mouse_only_handlers accessibility.invalid_nesting
accessibility.phrasing_content_violation accessibility.canvas_fallback_missing
accessibility.media_controls_missing accessibility.rtl_dir_missing
performance.render_blocking_scripts performance.large_images
performance.large_scripts performance.large_gifs performance.lcp_image_lazy
performance.document_write performance.duplicate_scripts
performance.unminified_js performance.unminified_css performance.preload_invalid
performance.empty_src performance.cache_control_conflict performance.srcset_sizes_invalid
transport.url_variant.trailing_slash transport.url_variant.uppercase
transport.url_variant.index_html transport.redirect_chain_robots_blocked transport.hsts_invalid
transport.content_type_invalid transport.asset_content_type_mismatch
transport.ua_redirect_mismatch transport.http_redirect_not_https_first
transport.meta_refresh_redirect transport.js_redirect crawling.sitemap_foreign_host
crawling.sitemap_canonical_mismatch crawling.sitemap_oversize crawling.sitemap_redirected_urls
crawling.sitemap_invalid_loc crawling.sitemap_invalid_lastmod crawling.sitemap_future_lastmod
crawling.sitemap_out_of_scope crawling.sitemap_unescaped_entities
crawling.robots_blocks_resources_yeti crawling.robots_blocks_resources_bingbot
crawling.robots_blocks_favicon crawling.robots_rule_errors crawling.robots_invalid_lines
crawling.robots_orphan_rules crawling.over_googlebot_size_limit
crawling.dynamic_serving_without_vary security.cookie_samesite_invalid
security.cookie_prefix_invalid security.cookie_syntax_invalid security.csp_unsafe_eval
security.csp_broad_script_source security.csp_insecure_scheme security.csp_duplicate_directives
security.csp_report_only_only security.x_frame_options_invalid
security.x_content_type_options_invalid security.referrer_policy_unsafe
security.cross_origin_policy_invalid security.info_disclosure_headers security.x_powered_by
security.sri_invalid site.missing_h1 site.duplicate_titles site.duplicate_descriptions
site.missing_descriptions site.multiple_h1 site.noindex_pages
geo.future_dates",
    ),
    (
        Severity::Low,
        "
not_found_page.redirects performance.asset_compression performance.img_dimensions_missing security.insecure_cookies content.heading_skip content.internal_nofollow content.plugins content.img_generic_filenames
content.parameter_heavy_links content.button_type_missing content.img_unsupported_format
content.unencoded_link_urls content.bidi_control_chars content.invalid_enum_attrs
content.time_datetime_invalid content.unknown_elements content.text_not_nfc
content.section_without_heading content.input_type_generic content.attr_unsafe_chars
accessibility.long_alt accessibility.redundant_alt accessibility.element_lang_invalid
accessibility.autocomplete_invalid accessibility.empty_table_headers accessibility.scope_invalid
accessibility.unnamed_repeated_landmarks accessibility.empty_summary
accessibility.page_title_generic accessibility.aria_deprecated_role
accessibility.label_title_only accessibility.multiple_labels
accessibility.landmark_not_top_level accessibility.duplicate_banner
accessibility.duplicate_contentinfo accessibility.content_outside_landmarks
accessibility.iframe_title_duplicate accessibility.html_xml_lang_mismatch
accessibility.definition_list_invalid accessibility.table_caption_missing
accessibility.inline_spacing_important accessibility.abbr_without_title
accessibility.justified_text accessibility.obsolete_attributes
accessibility.aria_html_attr_conflict accessibility.aria_deprecated_attr
accessibility.presentational_children_roles accessibility.presentation_semantic_children
accessibility.duplicate_landmark_names accessibility.landmark_role_unnamed
accessibility.tabbable_non_interactive accessibility.iframe_tabindex_negative
accessibility.decorative_img_conflict accessibility.alt_redundant_with_text
accessibility.figure_unlabeled accessibility.css_blink accessibility.dir_invalid
accessibility.form_conformance_errors performance.font_face_without_display
performance.css_import performance.layout_animations performance.legacy_font_formats
performance.legacy_javascript performance.asset_redirects
performance.vary_accept_encoding_missing performance.excess_preconnect
performance.preconnect_unused performance.script_attr_ineffective
performance.script_json_invalid performance.bfcache_blocked performance.iframe_lazy
performance.video_preload performance.third_party_embeds open_graph.image_under_1200
meta.favicon_duplicate_rel meta.charset_late meta.charset_duplicate meta.bom meta.bom_in_content
meta.theme_color_invalid meta.manifest_name_length meta.manifest_start_url_scope
meta.x_ua_compatible meta.content_language_meta meta.title_script_mismatch
meta.http_equiv_invalid security.sri_missing security.target_blank_noopener
security.deprecated_headers security.hpkp security.p3p security.inline_event_handlers
security.cors_wildcard security.protocol_relative_urls security.csp_unsafe_inline
security.csp_object_src_unrestricted security.csp_base_uri_unrestricted
transport.hsts_max_age_short transport.security_txt_expired transport.security_txt_invalid
crawling.robots_unsupported_directives crawling.script_cache_busting
not_found_page.third_party_calls indexing.robots_unknown_directives
indexing.data_nosnippet_invalid_element geo.llms_txt_link_format",
    ),
];

/// Problems when the thing is not there.
pub(super) const MISSING: [(Severity, &str); 3] = [
    (
        Severity::High,
        "
meta.title meta.viewport meta.html_lang meta.charset transport.https transport.http_status
transport.tls_certificate not_found_page.returns_404 crawling.robots_allows.all
crawling.robots_allows.googlebot crawling.robots_allows.bingbot crawling.robots_allows.yeti
crawling.ua_access.yeti crawling.ua_access.bingbot crawling.ua_access.googlebot_smartphone",
    ),
    (
        Severity::Medium,
        "
meta.description meta.canonical meta.favicon meta.favicon_ico_file meta.doctype open_graph.title
open_graph.description open_graph.image open_graph.url open_graph.image_file twitter.card
content.h1 accessibility.landmark_main accessibility.skip_link accessibility.html_lang_valid
transport.http_to_https_redirect transport.hsts performance.compression crawling.sitemap_any
crawling.robots_txt crawling.robots_declared_sitemaps links.favicon links.canonical
links.og_image links.manifest security.csp security.x_content_type_options
security.referrer_policy structured_data.json_ld structured_data.required.organization
structured_data.required.website structured_data.required.article
structured_data.required.product structured_data.required.breadcrumb_list
structured_data.required.faq_page structured_data.required.local_business
structured_data.required.event structured_data.required.job_posting
structured_data.required.software_app structured_data.required.video
structured_data.required.person structured_data.hreflang_reciprocal
structured_data.hreflang_self crawling.feed_valid",
    ),
    (
        Severity::Low,
        "
trust.privacy_policy meta.apple_touch_icon meta.apple_touch_icon_file meta.manifest meta.theme_color
meta.manifest_icons_192_512 meta.favicon_google_eligible open_graph.site_name open_graph.locale
open_graph.type open_graph.image_alt open_graph.image_width open_graph.image_height
twitter.image not_found_page.custom accessibility.landmark_nav accessibility.landmark_header
accessibility.landmark_footer accessibility.reduced_motion transport.http2
performance.cache_control performance.static_asset_cache performance.modern_image_formats
security.permissions_policy crawling.sitemap_lastmod crawling.robots_sitemap_directive
structured_data.type.organization structured_data.type.website
structured_data.type.breadcrumb_list geo.llms_txt trust.terms trust.copyright_year
links.twitter_image links.apple_touch_icon",
    ),
];

pub(super) fn severity(lists: &[(Severity, &str)], id: &str) -> Option<Severity> {
    lists
        .iter()
        .find(|(_, ids)| ids.split_whitespace().any(|known| known == id))
        .map(|(severity, _)| *severity)
}

/// What a page rendered in a browser has to show; static HTML cannot.
pub(super) const BROWSER_ONLY: &str = "Colour contrast, visible keyboard focus and its order, target size, content that scripts add and reflow at narrow widths are not judged from HTML. Check them with devup_runtime_audit (checks: markup, input-focus, page-health) on the running page.";
