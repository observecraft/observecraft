pub mod apm;
pub mod apm_monitors;
pub mod apm_pods;
pub mod apm_settings;
pub mod authentik_integration;
pub mod vanta_integration;
pub mod connector_oauth;
pub mod connectors;
pub mod fleetdm_integration;
pub mod gitlab_audit_integration;
pub mod google_workspace_integration;
pub mod aws_integration;
pub mod azure_integration;
pub mod entra_logs;
pub mod gcp_integration;
pub mod apps;
pub mod assist;
pub mod assist_agents;
pub mod assist_code;
pub mod assist_provider;
pub mod assist_runs;
pub mod assist_usage;
pub mod archives;
pub mod auth;
pub mod catalog;
pub mod changes;
pub mod ci;
pub mod cloud_map;
pub mod dashboard_reports;
pub mod dashboards;
pub mod derived_metrics;
pub mod deployment_gates;
pub mod data_jobs;
pub mod data_streams;
pub mod databases;
pub mod datadog_api;
pub mod downtimes;
pub mod error_tracking;
pub mod event_correlation;
pub mod event_settings;
pub mod events;
pub mod feature_flags;
pub mod fleet;
pub mod gitlab_ci;
pub mod gpu;
pub mod serverless;
pub mod sql_editor;
pub mod health;
pub mod hosts;
pub mod identity;
pub mod incident_views;
pub mod incidents;
pub mod integration_dashboards;
pub mod integration_installs;
pub mod ingest_keys;
pub mod instance;
pub mod kubernetes;
pub mod kubernetes_autoscaling;
pub mod kubernetes_integration;
pub mod kubernetes_recommender;
pub mod kubernetes_remediation;
pub mod kubernetes_rollouts;
pub mod live;
pub mod llm;
pub mod llm_attrs;
pub mod llm_checks;
pub mod log_indexes;
pub mod log_metrics;
pub mod log_pipelines;
pub mod log_restrictions;
pub mod sensitive_data_scanner;
pub mod logs_config;
pub mod log_aggregates;
pub mod log_analytics;
pub mod logs;
pub mod mcp;
pub mod metric_catalog;
pub mod metric_inventory;
pub mod metric_rules;
pub mod metrics;
pub mod monitor_engine;
pub mod monitor_formula;
pub mod monitors;
pub mod kafka_console;
pub mod network;
pub mod notebooks;
pub mod notifications;
pub mod on_call;
pub mod slack;
pub mod slack_app;
pub mod on_call_escalation;
pub mod on_call_links;
pub mod on_call_schedule;
pub mod portal_home;
pub mod pr_gates;
pub mod portal_sources;
pub mod portal_action_steps;
pub mod portal_actions;
pub mod portal_surveys;
pub mod portal_catalog;
pub mod portal_model;
pub mod portal_reports;
pub mod workflow_cron;
pub mod workflow_engine;
pub mod workflow_expr;
pub mod workflows;
pub mod profiles;
pub mod reference_tables;
pub mod resource_changes;
pub mod cloud_cost;
pub mod cloud_cost_bills;
pub mod cloud_cost_recommendations;
pub mod code_security;
pub mod code_security_model;
pub mod provenance;
pub mod remediation;
pub mod remediation_infra;
pub mod remediation_manifests;
pub mod remediation_model;
pub mod resource_policies;
pub mod resource_policy_rules;
pub mod tagging_policies;
pub mod tagging_rules;
pub mod scorecard_rules;
pub mod scorecards;
pub mod sheets;
pub mod service_checks;
pub mod spans;
pub mod standard_attributes;
pub mod slo_math;
pub mod slos;
pub mod status_pages;
pub mod sso;
pub mod synthetics;
pub mod watchdog;
pub mod synthetics_exec;
pub mod synthetics_net;
pub mod synthetics_settings;
pub mod synthetics_suites;
pub mod synthetics_browser;
pub mod ai_testing;
pub mod rum;
pub mod rum_analytics;
pub mod rum_replay;
pub mod appsec;
pub mod log_migration;
pub mod personal;
pub mod ai_guard;
pub mod ai_guard_engine;
pub mod workload_catalog;
pub mod workload_protection;
pub mod cloud_posture;
pub mod cloud_security;
pub mod cloud_security_explore;
pub mod cloud_security_rules;
pub mod security_catalog;
pub mod security_engine;
pub mod security_feed;
pub mod security_overview;
pub mod security_rules;
pub mod security_siem;
pub mod security_signals;
pub mod security_suppressions;
pub mod synthetics_explorer;

use axum::routing::{delete, get, patch, post};
use axum::Router;
use utoipa::OpenApi;

use crate::state::AppState;

#[derive(OpenApi)]
#[openapi(
    info(title = "ObserveCraft API", description = "API consumed by the ObserveCraft web app."),
    paths(
        health::healthz,
        health::readyz,
        mcp::handle,
        mcp::not_allowed,
        datadog_api::validate::validate,
        datadog_api::validate::validate_keys,
        datadog_api::current_user::current_user,
        datadog_api::cost::list_budgets,
        datadog_api::cost::get_budget,
        datadog_api::cost::upsert_budget,
        datadog_api::cost::delete_budget,
        datadog_api::cost::validate_budget,
        datadog_api::cost::upsert_custom_forecast,
        datadog_api::cost::get_custom_forecast,
        datadog_api::cost::delete_custom_forecast,
        datadog_api::cost::upload_custom_costs,
        datadog_api::cost::list_custom_costs,
        datadog_api::cost::get_custom_costs,
        datadog_api::cost::delete_custom_costs,
        cloud_cost_bills::list,
        cloud_cost_bills::create,
        cloud_cost_bills::set_enabled,
        cloud_cost_bills::remove,
        datadog_api::cost_bills::list_aws,
        datadog_api::cost_bills::get_aws,
        datadog_api::cost_bills::create_aws,
        datadog_api::cost_bills::update_aws,
        datadog_api::cost_bills::delete_aws,
        datadog_api::cost_bills::list_azure,
        datadog_api::cost_bills::get_azure,
        datadog_api::cost_bills::create_azure,
        datadog_api::cost_bills::update_azure,
        datadog_api::cost_bills::delete_azure,
        datadog_api::slos::create,
        datadog_api::slos::get_one,
        datadog_api::slos::update,
        datadog_api::slos::delete,
        datadog_api::slos::list,
        datadog_api::slos::search,
        datadog_api::slo_corrections::create,
        datadog_api::slo_corrections::get_one,
        datadog_api::slo_corrections::update,
        datadog_api::slo_corrections::delete,
        datadog_api::slo_corrections::list,
        datadog_api::slo_corrections::for_slo,
        datadog_api::dashboards::create,
        datadog_api::dashboards::get_one,
        datadog_api::dashboards::update,
        datadog_api::dashboards::delete_one,
        datadog_api::dashboards::delete_many,
        datadog_api::dashboards::restore_many,
        datadog_api::dashboards::list,
        datadog_api::dashboards::validate_widgets,
        datadog_api::dashboard_lists::list,
        datadog_api::dashboard_lists::create,
        datadog_api::dashboard_lists::get_one,
        datadog_api::dashboard_lists::update,
        datadog_api::dashboard_lists::delete_one,
        datadog_api::dashboard_lists::items,
        datadog_api::dashboard_lists::add_items,
        datadog_api::dashboard_lists::replace_items,
        datadog_api::dashboard_lists::remove_items,
        datadog_api::monitors::create,
        datadog_api::monitors::get_one,
        datadog_api::monitors::list,
        datadog_api::monitors::update,
        datadog_api::monitors::delete,
        datadog_api::monitors::validate,
        datadog_api::monitors::validate_existing,
        datadog_api::monitors::can_delete,
        datadog_api::monitors::search,
        datadog_api::downtimes::v1_create,
        datadog_api::downtimes::v1_get,
        datadog_api::downtimes::v1_list,
        datadog_api::downtimes::v1_update,
        datadog_api::downtimes::v1_cancel,
        datadog_api::downtimes::v1_cancel_by_scope,
        datadog_api::downtimes::v2_create,
        datadog_api::downtimes::v2_get,
        datadog_api::downtimes::v2_list,
        datadog_api::downtimes::v2_update,
        datadog_api::downtimes::v2_cancel,
        datadog_api::downtimes::v2_monitor_matches,
        datadog_api::users::list,
        datadog_api::users::get,
        datadog_api::users::create,
        datadog_api::users::update,
        datadog_api::users::disable,
        datadog_api::users::permissions,
        datadog_api::users::send_invitations,
        datadog_api::users::get_invitation,
        datadog_api::roles::list_permissions,
        datadog_api::roles::list,
        datadog_api::roles::get,
        datadog_api::roles::create,
        datadog_api::roles::update,
        datadog_api::roles::delete,
        datadog_api::roles::clone,
        datadog_api::roles::list_role_permissions,
        datadog_api::roles::add_permission,
        datadog_api::roles::remove_permission,
        datadog_api::roles::list_users,
        datadog_api::roles::add_user,
        datadog_api::roles::remove_user,
        datadog_api::rum::list,
        datadog_api::rum::get,
        datadog_api::rum::create,
        datadog_api::rum::update,
        datadog_api::rum::delete,
        datadog_api::security_findings::list,
        datadog_api::security_findings::search,
        datadog_api::security_findings::mute,
        datadog_api::csm_threats::list_policies,
        datadog_api::csm_threats::get_policy,
        datadog_api::csm_threats::create_policy,
        datadog_api::csm_threats::update_policy,
        datadog_api::csm_threats::delete_policy,
        datadog_api::csm_threats::download,
        datadog_api::csm_threats::list_rules,
        datadog_api::csm_threats::get_rule,
        datadog_api::csm_threats::create_rule,
        datadog_api::csm_threats::update_rule,
        datadog_api::csm_threats::delete_rule,
        datadog_api::csm_threats::list_agents,
        datadog_api::csm_threats::list_serverless_agents,
        datadog_api::csm_threats::coverage_hosts,
        datadog_api::csm_threats::coverage_serverless,
        datadog_api::csm_threats::coverage_cloud_accounts,
        datadog_api::ai_guard::evaluate,
        datadog_api::gcp_integration::list,
        datadog_api::gcp_integration::create,
        datadog_api::gcp_integration::update,
        datadog_api::gcp_integration::delete,
        datadog_api::gcp_integration::get_delegate,
        datadog_api::gcp_integration::make_delegate,
        datadog_api::azure_integration::list,
        datadog_api::azure_integration::create,
        datadog_api::azure_integration::update,
        datadog_api::azure_integration::delete,
        datadog_api::azure_integration::host_filters,
        datadog_api::aws_integration::list,
        datadog_api::aws_integration::create,
        datadog_api::aws_integration::get,
        datadog_api::aws_integration::update,
        datadog_api::aws_integration::delete,
        datadog_api::aws_integration::namespaces,
        datadog_api::aws_integration::logs_services,
        datadog_api::aws_integration::generate_external_id,
        datadog_api::aws_integration::iam_permissions,
        datadog_api::aws_integration::iam_permissions_standard,
        datadog_api::aws_integration::iam_permissions_resource_collection,
        datadog_api::apm_config::list_filters,
        datadog_api::apm_config::get_filter,
        datadog_api::apm_config::create_filter,
        datadog_api::apm_config::update_filter,
        datadog_api::apm_config::delete_filter,
        datadog_api::apm_config::reorder_filters,
        datadog_api::apm_config::list_metrics,
        datadog_api::apm_config::get_metric,
        datadog_api::apm_config::create_metric,
        datadog_api::apm_config::update_metric,
        datadog_api::apm_config::delete_metric,
        datadog_api::appsec::list_custom_rules,
        datadog_api::appsec::get_custom_rule,
        datadog_api::appsec::create_custom_rule,
        datadog_api::appsec::update_custom_rule,
        datadog_api::appsec::delete_custom_rule,
        datadog_api::appsec::list_exclusion_filters,
        datadog_api::appsec::get_exclusion_filter,
        datadog_api::appsec::create_exclusion_filter,
        datadog_api::appsec::update_exclusion_filter,
        datadog_api::appsec::delete_exclusion_filter,
        datadog_api::appsec::list_policies,
        datadog_api::appsec::get_policy,
        datadog_api::appsec::create_policy,
        datadog_api::appsec::update_policy,
        datadog_api::appsec::delete_policy,
        datadog_api::security_monitoring::list_rules,
        datadog_api::security_monitoring::create_rule,
        datadog_api::security_monitoring::validate_rule,
        datadog_api::security_monitoring::get_rule,
        datadog_api::security_monitoring::update_rule,
        datadog_api::security_monitoring::delete_rule,
        datadog_api::security_monitoring::list_signals,
        datadog_api::security_monitoring::search_signals,
        datadog_api::security_monitoring::get_signal,
        datadog_api::security_monitoring::signal_state,
        datadog_api::security_monitoring::signal_assignee,
        datadog_api::security_monitoring::signal_incidents,
        datadog_api::security_monitoring::list_suppressions,
        datadog_api::security_monitoring::create_suppression,
        datadog_api::security_monitoring::validate_suppression,
        datadog_api::security_monitoring::get_suppression,
        datadog_api::security_monitoring::update_suppression,
        datadog_api::security_monitoring::delete_suppression,
        datadog_api::teams::list,
        datadog_api::teams::get,
        datadog_api::teams::create,
        datadog_api::teams::update,
        datadog_api::teams::delete,
        datadog_api::teams::links,
        datadog_api::teams::create_link,
        datadog_api::teams::update_link,
        datadog_api::teams::link,
        datadog_api::teams::memberships,
        datadog_api::teams::user_memberships,
        datadog_api::teams::add_member,
        datadog_api::teams::update_member,
        datadog_api::teams::remove_member,
        datadog_api::keys::list_api_keys,
        datadog_api::keys::get_api_key,
        datadog_api::keys::create_api_key,
        datadog_api::keys::update_api_key,
        datadog_api::keys::delete_api_key,
        datadog_api::keys::list_my_app_keys,
        datadog_api::keys::create_my_app_key,
        datadog_api::keys::get_my_app_key,
        datadog_api::keys::update_my_app_key,
        datadog_api::keys::delete_my_app_key,
        datadog_api::keys::list_org_app_keys,
        datadog_api::keys::get_org_app_key,
        datadog_api::keys::update_org_app_key,
        datadog_api::keys::delete_org_app_key,
        logs::search,
        logs::histogram,
        logs::facets,
        logs::top,
        log_analytics::aggregate,
        error_tracking::search_issues,
        error_tracking::set_issue_state,
        error_tracking::issue_detail,
        error_tracking::issue_samples,
        error_tracking::issue_facets,
        logs::patterns,
        logs::fields,
        logs::suggest,
        logs::insights,
        live::live,
        apm::services,
        apm::resources,
        apm::service,
        apm::service_filters,
        apm_monitors::service_monitors,
        apm::deployments,
        apm::dependencies,
        apm::databases,
        apm::errors,
        apm::search_traces,
        apm::trace,
        apm::recommendations,
        apm::anomalies,
        apm::envs,
        apm_pods::pods,
        metrics::timeseries,
        metrics::dashboard::dashboard_query,
        metrics::dashboard::dashboard_live,
        metrics::scalar,
        metrics::grouped,
        metrics::distribution,
        metrics::catalog,
        metrics::volume,
        metric_catalog::stats,
        metric_catalog::detail,
        metrics::tag_values,
        derived_metrics::list,
        derived_metrics::create,
        derived_metrics::update,
        derived_metrics::delete,
        deployment_gates::list,
        deployment_gates::get,
        deployment_gates::create,
        deployment_gates::update,
        deployment_gates::delete,
        deployment_gates::evaluate,
        deployment_gates::evaluations,
        deployment_gates::evaluation,
        pr_gates::list,
        pr_gates::create,
        pr_gates::update,
        pr_gates::delete,
        pr_gates::evaluate,
        metric_rules::list,
        metric_rules::create,
        metric_rules::update,
        metric_rules::delete,
        metric_rules::overview,
        dashboards::search,
        dashboards::recent,
        dashboards::get_one,
        dashboards::create,
        dashboards::update,
        dashboards::clone,
        dashboards::delete,
        dashboards::restore,
        dashboards::lists,
        dashboards::create_list,
        dashboards::add_to_list,
        dashboards::monitor_summary,
        assist::status,
        assist::get_settings,
        assist::update_settings,
        assist::list_conversations,
        assist::get_conversation,
        assist::delete_conversation,
        assist::chat,
        assist::approve,
        assist::report,
        assist_provider::get_provider,
        assist_provider::put_provider,
        assist_provider::delete_provider,
        assist_provider::test_provider,
        assist_runs::start_run,
        assist_runs::search_runs,
        assist_runs::get_run,
        assist_runs::cancel_run,
        assist_runs::run_feedback,
        assist_runs::get_run_settings,
        assist_runs::put_run_settings,
        assist_runs::list_memories,
        assist_runs::add_memory,
        assist_runs::delete_memory,
        assist_runs::investigation_monitors,
        assist_runs::set_monitor_auto,
        assist_runs::investigation_report,
        assist_runs::analyzed_signals,
        assist_agents::list_agents,
        assist_agents::get_agent,
        assist_agents::create_agent,
        assist_agents::update_agent,
        assist_agents::delete_agent,
        assist_agents::run_agent,
        assist_agents::draft_agent,
        assist_usage::get_credits,
        assist_usage::put_credits,
        assist_usage::usage,
        assist_code::connections,
        assist_code::list_repos,
        assist_code::add_repo,
        assist_code::remove_repo,
        assist_code::get_settings,
        assist_code::put_settings,
        assist_code::start_session,
        assist_code::pull_request,
        assist_code::code_usage,
        notebooks::search,
        notebooks::get_one,
        notebooks::create,
        notebooks::update,
        notebooks::clone,
        notebooks::delete,
        notebooks::restore,
        notebooks::set_favorite,
        dashboard_reports::list,
        dashboard_reports::options,
        dashboard_reports::get_one,
        dashboard_reports::create,
        dashboard_reports::update,
        dashboard_reports::delete,
        dashboard_reports::subscribe,
        dashboard_reports::preview,
        dashboard_reports::send_now,
        sheets::search,
        sheets::get_one,
        sheets::create,
        sheets::update,
        sheets::delete,
        events::search,
        events::fields,
        events::work_items,
        event_settings::list_correlators,
        event_settings::create_correlator,
        event_settings::update_correlator,
        event_settings::delete_correlator,
        event_settings::list_windows,
        event_settings::create_window,
        event_settings::delete_window,
        event_settings::list_attributes,
        event_settings::create_attribute,
        event_settings::update_attribute,
        event_settings::delete_attribute,
        event_settings::set_value,
        service_checks::list,
        service_checks::detail,
        watchdog::alerts,
        network::flows,
        network::dns,
        profiles::search,
        profiles::overview,
        profiles::flamegraph,
        profiles::insights,
        profiles::set_insight_state,
        fleet::agents,
        fleet::agent,
        fleet::configurations,
        fleet::integration_hosts,
        hosts::search,
        hosts::detail,
        hosts::metrics,
        hosts::processes,
        hosts::pods,
        hosts::containers,
        catalog::search,
        changes::search,
        resource_policies::search,
        resource_changes::search,
        cloud_cost::query,
        cloud_cost::tags,
        cloud_cost::unit_costs,
        cloud_cost::commitments,
        cloud_cost_recommendations::recommendations,
        code_security::list_library_vulnerabilities,
        code_security::list_advisories,
        code_security::get_advisory,
        code_security::list_findings,
        code_security::list_iast,
        code_security::summary,
        code_security::repositories,
        code_security::inventory_libraries,
        code_security::inventory_services,
        code_security::rules,
        code_security::pull_requests,
        code_security::triage,
        code_security::setup,
        code_security::gitlab_import,
        remediation::remediation,
        remediation::explain,
        remediation::fix,
        remediation::get_fix,
        remediation::open_merge_request,
        remediation::add_tags,
        datadog_api::cost::budget_summaries,
        datadog_api::cost::ui_budget,
        datadog_api::cost::ui_save_budget,
        datadog_api::cost::ui_delete_budget,
        resource_policies::attributes,
        resource_policies::preview,
        resource_policies::get,
        resource_policies::create,
        resource_policies::update,
        resource_policies::delete,
        tagging_policies::list,
        tagging_policies::coverage,
        tagging_policies::create,
        tagging_policies::get,
        tagging_policies::update,
        tagging_policies::delete,
        provenance::resources,
        cloud_map::cloud_map,
        gpu::search,
        gpu::timeseries,
        serverless::search,
        serverless::timeseries,
        serverless::invocations,
        sql_editor::schema,
        sql_editor::templates,
        sql_editor::run,
        sql_editor::list_queries,
        sql_editor::create_query,
        sql_editor::update_query,
        sql_editor::delete_query,
        databases::search,
        databases::instance,
        data_jobs::search,
        data_streams::map,
        data_streams::measure,
        data_streams::node,
        kafka_console::console,
        kubernetes::search,
        kubernetes::detail,
        kubernetes_integration::clusters,
        kubernetes_autoscaling::overview,
        kubernetes_autoscaling::update_settings,
        kubernetes_autoscaling::create_profile,
        kubernetes_autoscaling::update_profile,
        kubernetes_autoscaling::delete_profile,
        kubernetes_remediation::list,
        kubernetes_rollouts::list,
        identity::me,
        identity::update_me,
        identity::search_users,
        identity::invite,
        identity::update_user,
        identity::roles,
        identity::search_teams,
        identity::create_team,
        identity::mappings,
        identity::create_mapping,
        identity::delete_mapping,
        incidents::search,
        incidents::get_one,
        incidents::declare,
        incidents::update,
        incidents::timeline,
        incidents::add_note,
        incidents::add_impact,
        incidents::add_followup,
        incidents::update_followup,
        incident_views::set_important,
        incident_views::responders,
        incident_views::add_responder,
        incident_views::remove_responder,
        incident_views::pages,
        incident_views::create_page,
        incident_views::update_page,
        incident_views::notifications,
        incident_views::create_notification,
        incident_views::documents,
        incident_views::add_document,
        incident_views::remove_document,
        incident_views::postmortem,
        incident_views::generate_postmortem,
        incident_views::update_postmortem,
        identity::login_link,
        identity::audit_trail,
        auth::config,
        auth::login,
        auth::mfa_verify,
        auth::logout,
        auth::link_info,
        auth::accept_link,
        auth::logout_all,
        auth::change_password,
        auth::sessions,
        auth::revoke_session,
        auth::mfa_setup,
        auth::mfa_enable,
        auth::mfa_disable,
        auth::my_orgs,
        auth::switch_org,
        notifications::list,
        notifications::create,
        notifications::delete,
        notifications::test,
        notifications::deliveries,
        slack::overview,
        slack::connect,
        slack::disconnect,
        slack::conversations,
        slack::add_channel,
        slack::edit_channel,
        slack::remove_channel,
        slack::test_channel,
        slack::oauth_start,
        slack::oauth_callback,
        slack_app::commands,
        slack_app::events,
        slack::interactive,
        datadog_api::slack_integration::list,
        datadog_api::slack_integration::create,
        datadog_api::slack_integration::get,
        datadog_api::slack_integration::update,
        datadog_api::slack_integration::delete,
        on_call_links::confirm,
        on_call_links::act,
        on_call::list_schedules,
        on_call::get_schedule,
        on_call::create_schedule,
        on_call::update_schedule,
        on_call::delete_schedule,
        on_call::schedule_shifts,
        on_call::preview_schedule,
        on_call::create_override,
        on_call::delete_override,
        on_call::my_shifts,
        on_call::list_policies,
        on_call::get_policy,
        on_call::create_policy,
        on_call::update_policy,
        on_call::delete_policy,
        on_call::list_teams,
        on_call::set_routing,
        on_call::search_pages,
        on_call::get_page,
        on_call::create_page,
        on_call::acknowledge_page,
        on_call::resolve_page,
        on_call::reassign_page,
        on_call::get_profile,
        on_call::update_profile,
        on_call::test_profile,
        on_call::analytics,
        ingest_keys::list,
        archives::list,
        archives::test,
        archives::create,
        archives::update,
        archives::delete,
        archives::runs,
        archives::run_now,
        archives::create_search,
        archives::list_searches,
        archives::get_search_detail,
        archives::delete_search,
        archives::create_rehydration,
        archives::list_rehydrations,
        archives::expire_rehydration,
        ingest_keys::create,
        ingest_keys::revoke,
        instance::list_orgs,
        instance::create_org,
        instance::update_org,
        instance::delete_org,
        instance::update_limits,
        log_indexes::list,
        log_indexes::create,
        log_indexes::update,
        log_indexes::delete,
        log_indexes::reorder,
        log_indexes::get_settings,
        log_indexes::update_settings,
        log_pipelines::list,
        log_pipelines::create,
        log_pipelines::update,
        log_pipelines::set_enabled,
        log_pipelines::delete,
        log_pipelines::reorder,
        log_pipelines::test,
        log_pipelines::grok,
        log_pipelines::library_list,
        log_pipelines::install,
        log_metrics::list,
        log_metrics::create,
        log_metrics::update,
        log_metrics::delete,
        log_restrictions::list,
        log_restrictions::create,
        log_restrictions::update,
        log_restrictions::delete,
        log_restrictions::assign_role,
        log_restrictions::unassign_role,
        log_restrictions::assign_team,
        log_restrictions::unassign_team,
        log_restrictions::preview,
        sensitive_data_scanner::get_configuration,
        sensitive_data_scanner::standard_patterns,
        sensitive_data_scanner::create_group,
        sensitive_data_scanner::update_group,
        sensitive_data_scanner::delete_group,
        sensitive_data_scanner::reorder_groups,
        sensitive_data_scanner::reorder_rules,
        sensitive_data_scanner::create_rule,
        sensitive_data_scanner::update_rule,
        sensitive_data_scanner::delete_rule,
        sensitive_data_scanner::test,
        logs_config::list_destinations,
        logs_config::create_destination,
        logs_config::update_destination,
        logs_config::set_destination_enabled,
        logs_config::delete_destination,
        logs_config::test_destination,
        logs_config::get_flex,
        logs_config::update_flex,
        logs_config::pipelines_usage,
        standard_attributes::list,
        standard_attributes::create,
        standard_attributes::update,
        standard_attributes::delete,
        standard_attributes::reset,
        reference_tables::list,
        reference_tables::create,
        reference_tables::get_one,
        reference_tables::replace,
        reference_tables::delete,
        status_pages::list,
        status_pages::create,
        status_pages::get_one,
        status_pages::update,
        status_pages::delete,
        status_pages::create_notice,
        status_pages::update_notice,
        status_pages::delete_notice,
        status_pages::monitor_components,
        status_pages::get_public,
        synthetics::locations,
        synthetics::search,
        synthetics::get_one,
        synthetics::create,
        synthetics::update,
        synthetics::delete,
        synthetics::run_now,
        synthetics::try_request,
        synthetics::results,
        synthetics::result,
        rum::list_applications,
        rum::get_application,
        rum::create_application,
        rum::update_application,
        rum::delete_application,
        rum::search_events,
        rum::facets,
        rum::summary,
        rum_analytics::report,
        rum_replay::session_replay,
        rum_replay::watched,
        rum_replay::history,
        rum_replay::list_playlists,
        rum_replay::get_playlist,
        rum_replay::create_playlist,
        rum_replay::update_playlist,
        rum_replay::delete_playlist,
        rum_replay::add_session,
        rum_replay::remove_session,
        rum_replay::heatmap,
        security_rules::list,
        security_rules::get,
        security_rules::create,
        security_rules::update,
        security_rules::delete,
        security_rules::set_enabled,
        security_suppressions::list,
        security_suppressions::create,
        security_suppressions::update,
        security_suppressions::delete,
        security_signals::search,
        security_signals::get,
        security_signals::state,
        security_signals::assignee,
        security_signals::bulk,
        security_siem::packs,
        security_siem::set_pack,
        security_siem::overview,
        security_overview::overview,
        security_overview::inbox,
        security_feed::feed,
        workload_protection::summary,
        workload_protection::events,
        workload_protection::findings,
        workload_protection::agents,
        workload_protection::list_policies,
        workload_protection::create_policy,
        workload_protection::update_policy,
        workload_protection::delete_policy,
        workload_protection::download,
        workload_protection::list_rules,
        workload_protection::create_rule,
        workload_protection::update_rule,
        workload_protection::delete_rule,
        gcp_integration::setup,
        gcp_integration::list_accounts,
        gcp_integration::create_account,
        gcp_integration::update_account,
        gcp_integration::delete_account,
        gcp_integration::account_status,
        azure_integration::list_accounts,
        azure_integration::create_account,
        azure_integration::update_account,
        azure_integration::delete_account,
        azure_integration::account_status,
        entra_logs::get_entra_logs,
        entra_logs::put_entra_logs,
        entra_logs::test_entra_logs,
        authentik_integration::get_authentik,
        vanta_integration::get_vanta,
        vanta_integration::put_vanta,
        vanta_integration::delete_vanta,
        vanta_integration::test_vanta,
        vanta_integration::preview_vanta,
        vanta_integration::sync_vanta,
        authentik_integration::put_authentik,
        authentik_integration::delete_authentik,
        authentik_integration::test_authentik,
        authentik_integration::sync_authentik,
        connectors::list_connectors,
        connectors::get_connector,
        connectors::list_connections,
        connectors::create_connection,
        connectors::update_connection,
        connectors::delete_connection,
        connectors::test_connection,
        connectors::sync_connection,
        connectors::create_push,
        connector_oauth::start,
        connector_oauth::callback,
        fleetdm_integration::get_fleetdm,
        fleetdm_integration::put_fleetdm,
        fleetdm_integration::delete_fleetdm,
        fleetdm_integration::test_fleetdm,
        fleetdm_integration::sync_fleetdm,
        gitlab_audit_integration::get_gitlab_audit,
        gitlab_audit_integration::put_gitlab_audit,
        gitlab_audit_integration::delete_gitlab_audit,
        gitlab_audit_integration::test_gitlab_audit,
        gitlab_audit_integration::sync_gitlab_audit,
        google_workspace_integration::get_google_workspace,
        google_workspace_integration::put_google_workspace,
        google_workspace_integration::delete_google_workspace,
        google_workspace_integration::test_google_workspace,
        google_workspace_integration::sync_google_workspace,
        integration_installs::list,
        integration_installs::install,
        integration_installs::uninstall,
        aws_integration::setup,
        aws_integration::external_id,
        aws_integration::list_accounts,
        aws_integration::get_account,
        aws_integration::create_account,
        aws_integration::update_account,
        aws_integration::delete_account,
        aws_integration::account_status,
        apm_settings::overview,
        apm_settings::volume,
        apm_settings::ingestion,
        apm_settings::get_defaults,
        apm_settings::update_defaults,
        apm_settings::list_filters,
        apm_settings::create_filter,
        apm_settings::update_filter,
        apm_settings::delete_filter,
        apm_settings::reorder_filters,
        apm_settings::list_metrics,
        apm_settings::create_metric,
        apm_settings::update_metric,
        apm_settings::delete_metric,
        apm_settings::list_pipelines,
        apm_settings::create_pipeline,
        apm_settings::update_pipeline,
        apm_settings::delete_pipeline,
        ai_guard::settings,
        ai_guard::update_settings,
        ai_guard::summary,
        ai_guard::evaluations,
        ai_guard::evaluation,
        ai_guard::playground,
        ai_guard::discover,
        ai_guard::categories,
        log_migration::translate,
        log_migration::list,
        log_migration::get_one,
        log_migration::create,
        log_migration::delete,
        log_migration::migrate,
        personal::get_preferences,
        personal::set_preferences,
        personal::email_subscriptions,
        personal::unsubscribe_report,
        personal::send_verification,
        personal::verify,
        appsec::traces,
        appsec::attackers,
        appsec::users,
        appsec::findings,
        appsec::endpoints,
        appsec::services,
        appsec::overview,
        appsec::business_logic,
        appsec::denylist,
        appsec::block,
        appsec::unblock,
        appsec::policies,
        appsec::waf_list,
        appsec::waf_create,
        appsec::waf_update,
        appsec::waf_delete,
        appsec::setting,
        appsec::set_setting,
        cloud_security::summary,
        cloud_security::misconfigurations,
        cloud_posture::scans,
        cloud_posture::scan_now,
        cloud_security::vulnerabilities,
        cloud_security::explore_vulnerabilities,
        cloud_security::resources,
        cloud_security::packages,
        cloud_security::cves,
        synthetics_browser::artifact,
        ai_testing::start_job,
        ai_testing::search_proposals,
        ai_testing::accept,
        ai_testing::reject,
        ai_testing::list_profiles,
        ai_testing::create_profile,
        ai_testing::update_profile,
        ai_testing::delete_profile,
        synthetics_suites::search_suites,
        synthetics_suites::get_suite,
        synthetics_suites::create_suite,
        synthetics_suites::update_suite,
        synthetics_suites::delete_suite,
        synthetics_explorer::search_results,
        synthetics_explorer::coverage,
        synthetics_settings::get_settings,
        synthetics_settings::update_settings,
        synthetics_settings::list_variables,
        synthetics_settings::create_variable,
        synthetics_settings::update_variable,
        synthetics_settings::delete_variable,
        scorecards::get_overview,
        scorecards::setup,
        scorecards::evaluate_now,
        scorecards::create_rule,
        scorecards::update_rule,
        scorecards::delete_rule,
        scorecards::set_outcomes,
        scorecards::update_metadata,
        feature_flags::list,
        feature_flags::get_one,
        feature_flags::create,
        feature_flags::update,
        feature_flags::delete,
        feature_flags::update_environment,
        feature_flags::history,
        feature_flags::flag_history,
        feature_flags::list_environments,
        feature_flags::create_environment,
        feature_flags::update_environment_settings,
        feature_flags::delete_environment,
        portal_home::get_connectors,
        portal_home::put_connector,
        portal_home::delete_connector,
        portal_home::test_connector,
        portal_home::get_identities,
        portal_home::put_identities,
        portal_home::pull_requests,
        portal_home::tickets,
        portal_home::entities,
        portal_home::add_favorite,
        portal_home::remove_favorite,
        portal_home::get_apps,
        portal_home::create_app,
        portal_home::update_app,
        portal_home::delete_app,
        portal_home::get_sources,
        portal_surveys::list_surveys,
        portal_surveys::get_survey,
        portal_surveys::create_survey,
        portal_surveys::update_survey,
        portal_surveys::delete_survey,
        portal_surveys::survey_form,
        portal_surveys::submit_response,
        portal_surveys::survey_results,
        portal_surveys::list_responses,
        portal_actions::list_actions,
        portal_actions::get_action,
        portal_actions::create_action,
        portal_actions::update_action,
        portal_actions::delete_action,
        portal_actions::run_action,
        portal_actions::list_runs,
        portal_catalog::catalog,
        portal_catalog::list_entities,
        portal_catalog::get_entity,
        portal_catalog::upsert_entity,
        portal_catalog::update_entity,
        portal_catalog::delete_entity,
        portal_catalog::import_entities,
        portal_reports::teams,
        portal_reports::scorecards,
        portal_reports::list_dashboards,
        portal_reports::set_dashboards,
        workflows::list_workflows,
        workflows::get_workflow,
        workflows::create_workflow,
        workflows::update_workflow,
        workflows::delete_workflow,
        workflows::publish_workflow,
        workflows::unpublish_workflow,
        workflows::create_token,
        workflows::run_workflow,
        workflows::trigger_workflow,
        workflows::list_runs,
        workflows::get_run,
        workflows::cancel_run,
        apps::list_apps,
        apps::get_app,
        apps::create_app,
        apps::update_app,
        apps::delete_app,
        apps::run_app,
        instance::audit,
        auth::app_keys,
        auth::create_app_key,
        auth::revoke_app_key,
        auth::security,
        sso::discover_sso,
        sso::saml_metadata,
        sso::saml_login,
        sso::saml_acs,
        sso::oidc_login,
        sso::oidc_callback,
        sso::get_settings,
        sso::update_settings,
        monitors::search,
        monitors::triggered,
        monitors::get_one,
        monitors::create,
        monitors::update,
        monitors::clone,
        monitors::bulk,
        monitors::history,
        monitors::preview,
        monitors::quality,
        downtimes::search,
        downtimes::create,
        downtimes::cancel,
        slos::search,
        slos::get_one,
        slos::create,
        slos::update,
        slos::delete,
        slos::list_corrections,
        slos::create_correction,
        slos::update_correction,
        slos::delete_correction,
        ci::executions,
        ci::facets,
        ci::charts,
        ci::pipeline,
        ci::aggregations,
        ci::overview,
        ci::flaky,
        ci::set_flaky_state,
        ci::dora,
        ci::repositories,
        gitlab_ci::get_gitlab,
        gitlab_ci::put_gitlab,
        gitlab_ci::delete_gitlab,
        gitlab_ci::test_gitlab,
        gitlab_ci::sync_gitlab,
        spans::search,
        spans::facets,
        spans::analytics,
        spans::summary,
        spans::percentile,
        llm::overview,
        llm::facets,
        llm::search_traces,
        llm::trace,
        llm::evaluations,
    ),
    // Sent inside the SSE stream rather than as a response body, so it must be listed explicitly
    // (and the kind of the recursive WorkflowStep, which `no_recursion` leaves out).
    components(schemas(live::LiveTailBatch, workflow_engine::WorkflowStepKind)),
    tags(
        (name = "logs", description = "Log search, facets, histogram and live tail"),
        (name = "sensitive-data-scanner", description = "Sensitive Data Scanner: scanning groups and rules that redact and tag sensitive data in logs, and the standard pattern library"),
        (name = "code-security", description = "Code Security: vulnerable libraries, static findings, runtime code vulnerabilities and advisories"),
        (name = "remediation", description = "Remediation of security findings: explanations, fixes in code and in infrastructure, provenance tags and their merge requests"),
        (name = "apm", description = "Services, endpoints, dependencies and traces computed from spans"),
        (name = "metrics", description = "Metric queries for dashboards (OTel metrics and span-derived trace.* metrics)"),
        (name = "dashboards", description = "Dashboards, dashboard lists and the monitor summary widget"),
        (name = "assist", description = "Assist: the AI assistant, a chat over the org's data with tools"),
        (name = "notebooks", description = "Notebooks: documents of Markdown and live query cells"),
        (name = "infrastructure", description = "Hosts, built from host metrics, spans and logs"),
        (name = "tagging", description = "Tagging policies, their coverage, and where resources come from (provenance)"),
        (name = "fleet", description = "Fleet Automation: the Datadog Agents and OpenTelemetry Collectors sending data, their versions, checks and reported configuration (read-only)"),
        (name = "databases", description = "Database Monitoring and Data Jobs, built from database, Spark and Airflow integration metrics"),
        (name = "events", description = "Events from the Datadog Agent and the events API"),
        (name = "data-streams", description = "Data Streams Monitoring: messaging pathways from spans and the Kafka console"),
        (name = "network", description = "Network flows from the Datadog Agent's system-probe"),
        (name = "profiles", description = "Continuous profiles from Datadog's profilers: explorer, flame graphs and insights"),
        (name = "orchestration", description = "Kubernetes and ECS Explorers: objects, containers, utilization and events sent by the collectors"),
        (name = "identity", description = "Profile, users, roles, teams and SAML group mappings"),
        (name = "incidents", description = "Incident management and status pages"),
        (name = "llm", description = "LLM Observability: LLM spans (OpenTelemetry GenAI, OpenLLMetry, dd-trace LLM Observability tags), estimated cost and built-in evaluations"),
        (name = "ci", description = "Software Delivery: CI pipeline executions, flaky tests and DORA metrics from CI/CD traces"),
        (name = "monitors", description = "Monitors, their evaluation history and downtimes"),
        (name = "slos", description = "Service level objectives, their status and error budget, and corrections"),
        (name = "on-call", description = "On-Call: schedules, escalation policies, team routing, pages and notification preferences"),
        (name = "synthetics", description = "Synthetic API tests (HTTP, SSL, DNS, TCP) run by the server, their results and uptime"),
        (name = "scorecards", description = "Developer Portal scorecards: rules evaluated per service, their levels and service metadata"),
        (name = "feature_flags", description = "Feature flags, their targeting per environment and history; SDKs evaluate them over OFREP at the intake"),
        (name = "portal", description = "Developer Portal: home (connectors, identities, pull requests, tickets, entities, apps), the Software Catalog (telemetry and entity definitions v3), reports, settings, surveys and self-service actions"),
        (name = "automation", description = "Workflow Automation (workflows, triggers, runs) and App Builder"),
        (name = "auth", description = "Sign-in (password, MFA, SAML, OIDC), sessions, application keys and login methods"),
        (name = "datadog-api", description = "Datadog-compatible management API for Datadog's Terraform provider and API clients: DD-API-KEY / DD-APPLICATION-KEY headers, Datadog's paths and error shape"),
        (name = "mcp", description = "MCP server for AI agents (Model Context Protocol over Streamable HTTP, application key auth): read-only tools over logs, metrics, traces, monitors, incidents and more"),
        (name = "health")
    )
)]
pub struct ApiDoc;

/// Every route: the API behind the session / application-key middleware, and the Datadog-compatible
/// routes, which authenticate with Datadog's key headers themselves ([`datadog_api`]).
pub fn app(state: AppState) -> Router<AppState> {
    router().layer(axum::middleware::from_fn_with_state(state, crate::auth::require)).merge(datadog_api::router()).merge(mcp::router())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route(
            "/api/openapi.json",
            get(|| async { axum::Json(ApiDoc::openapi()) }),
        )
        .route("/api/v1/logs/search", post(logs::search))
        .route("/api/v1/logs/histogram", post(logs::histogram))
        .route("/api/v1/logs/facets", post(logs::facets))
        .route("/api/v1/logs/top", post(logs::top))
        .route("/api/v1/logs/aggregate", post(log_analytics::aggregate))
        .route("/api/v1/error-tracking/issues/search", post(error_tracking::search_issues))
        .route("/api/v1/error-tracking/issues/{id}/state", post(error_tracking::set_issue_state))
        .route("/api/v1/error-tracking/issues/facets", post(error_tracking::issue_facets))
        .route("/api/v1/error-tracking/issues/{id}", post(error_tracking::issue_detail))
        .route("/api/v1/error-tracking/issues/{id}/samples", post(error_tracking::issue_samples))
        .route("/api/v1/logs/patterns", post(logs::patterns))
        .route("/api/v1/logs/fields", post(logs::fields))
        .route("/api/v1/logs/suggest", post(logs::suggest))
        .route("/api/v1/logs/insights", post(logs::insights))
        .route("/api/v1/logs/live", get(live::live))
        .route("/api/v1/apm/services", post(apm::services))
        .route("/api/v1/apm/resources", post(apm::resources))
        .route("/api/v1/apm/service", post(apm::service))
        .route("/api/v1/apm/service/filters", post(apm::service_filters))
        .route("/api/v1/apm/service/monitors", post(apm_monitors::service_monitors))
        .route("/api/v1/apm/deployments", post(apm::deployments))
        .route("/api/v1/apm/dependencies", post(apm::dependencies))
        .route("/api/v1/apm/databases", post(apm::databases))
        .route("/api/v1/apm/errors", post(apm::errors))
        .route("/api/v1/apm/traces/search", post(apm::search_traces))
        .route("/api/v1/apm/traces/{trace_id}", get(apm::trace))
        .route("/api/v1/apm/recommendations", post(apm::recommendations))
        .route("/api/v1/apm/anomalies", post(apm::anomalies))
        .route("/api/v1/apm/envs", post(apm::envs))
        .route("/api/v1/apm/pods", post(apm_pods::pods))
        .route("/api/v1/query/timeseries", post(metrics::timeseries))
        .route(
            "/api/v1/query/dashboard",
            post(metrics::dashboard::dashboard_query),
        )
        .route(
            "/api/v1/query/dashboard/live",
            post(metrics::dashboard::dashboard_live),
        )
        .route("/api/v1/query/scalar", post(metrics::scalar))
        .route("/api/v1/query/grouped", post(metrics::grouped))
        .route("/api/v1/query/distribution", post(metrics::distribution))
        .route("/api/v1/metrics", get(metrics::catalog))
        .route("/api/v1/metrics/volume", post(metrics::volume))
        .route("/api/v1/metrics/catalog/stats", post(metric_catalog::stats))
        .route("/api/v1/metrics/detail", post(metric_catalog::detail))
        .route("/api/v1/metrics/derived", get(derived_metrics::list).post(derived_metrics::create))
        .route("/api/v1/metrics/derived/{id}", axum::routing::put(derived_metrics::update).delete(derived_metrics::delete))
        .route("/api/v1/deployment-gates", get(deployment_gates::list).post(deployment_gates::create))
        .route("/api/v1/deployment-gates/evaluate", post(deployment_gates::evaluate))
        .route("/api/v1/deployment-gates/evaluations", get(deployment_gates::evaluations))
        .route("/api/v1/deployment-gates/evaluations/{id}", get(deployment_gates::evaluation))
        .route("/api/v1/deployment-gates/{id}", get(deployment_gates::get).put(deployment_gates::update).delete(deployment_gates::delete))
        .route("/api/v1/pr-gates/rules", get(pr_gates::list).post(pr_gates::create))
        .route("/api/v1/pr-gates/rules/{id}", axum::routing::put(pr_gates::update).delete(pr_gates::delete))
        .route("/api/v1/pr-gates/evaluate", post(pr_gates::evaluate))
        .route("/api/v1/metrics/rules", get(metric_rules::list).post(metric_rules::create))
        .route("/api/v1/metrics/rules/overview", post(metric_rules::overview))
        .route("/api/v1/metrics/rules/{id}", axum::routing::put(metric_rules::update).delete(metric_rules::delete))
        .route("/api/v1/tags/{key}/values", get(metrics::tag_values))
        .route("/api/v1/dashboards", post(dashboards::create))
        .route("/api/v1/dashboards/search", post(dashboards::search))
        .route("/api/v1/assist/status", get(assist::status))
        .route("/api/v1/assist/settings", get(assist::get_settings).put(assist::update_settings))
        .route("/api/v1/assist/conversations", get(assist::list_conversations))
        .route("/api/v1/assist/conversations/{id}", get(assist::get_conversation).delete(assist::delete_conversation))
        .route("/api/v1/assist/conversations/{id}/approve", post(assist::approve))
        .route("/api/v1/assist/chat", post(assist::chat))
        .route("/api/v1/assist/reports", post(assist::report))
        .route("/api/v1/assist/provider", get(assist_provider::get_provider).put(assist_provider::put_provider).delete(assist_provider::delete_provider))
        .route("/api/v1/assist/provider/test", post(assist_provider::test_provider))
        .route("/api/v1/assist/runs", post(assist_runs::start_run))
        .route("/api/v1/assist/runs/search", post(assist_runs::search_runs))
        .route("/api/v1/assist/runs/report", post(assist_runs::investigation_report))
        .route("/api/v1/assist/runs/{id}", get(assist_runs::get_run))
        .route("/api/v1/assist/runs/{id}/cancel", post(assist_runs::cancel_run))
        .route("/api/v1/assist/runs/{id}/feedback", post(assist_runs::run_feedback))
        .route("/api/v1/assist/run-settings", get(assist_runs::get_run_settings).put(assist_runs::put_run_settings))
        .route("/api/v1/assist/memories", get(assist_runs::list_memories).post(assist_runs::add_memory))
        .route("/api/v1/assist/memories/{id}", delete(assist_runs::delete_memory))
        .route("/api/v1/assist/investigations/monitors", get(assist_runs::investigation_monitors))
        .route("/api/v1/assist/security/signals", post(assist_runs::analyzed_signals))
        .route("/api/v1/assist/agents", get(assist_agents::list_agents).post(assist_agents::create_agent))
        .route("/api/v1/assist/agents/draft", post(assist_agents::draft_agent))
        .route("/api/v1/assist/agents/{id}", get(assist_agents::get_agent).put(assist_agents::update_agent).delete(assist_agents::delete_agent))
        .route("/api/v1/assist/agents/{id}/run", post(assist_agents::run_agent))
        .route("/api/v1/assist/credits", get(assist_usage::get_credits).put(assist_usage::put_credits))
        .route("/api/v1/assist/usage", post(assist_usage::usage))
        .route("/api/v1/assist/code/connections", get(assist_code::connections))
        .route("/api/v1/assist/code/repos", get(assist_code::list_repos).post(assist_code::add_repo))
        .route("/api/v1/assist/code/repos/remove", post(assist_code::remove_repo))
        .route("/api/v1/assist/code/settings", get(assist_code::get_settings).put(assist_code::put_settings))
        .route("/api/v1/assist/code/sessions", post(assist_code::start_session))
        .route("/api/v1/assist/code/sessions/{id}/pull-request", post(assist_code::pull_request))
        .route("/api/v1/assist/code/usage", post(assist_code::code_usage))
        .route("/api/v1/remediation", post(remediation::remediation))
        .route("/api/v1/remediation/explain", post(remediation::explain))
        .route("/api/v1/remediation/fix", post(remediation::fix))
        .route("/api/v1/remediation/fixes/{id}", get(remediation::get_fix))
        .route("/api/v1/remediation/fixes/{id}/merge-request", post(remediation::open_merge_request))
        .route("/api/v1/remediation/add-tags", post(remediation::add_tags))
        .route("/api/v1/assist/investigations/monitors/{id}", axum::routing::put(assist_runs::set_monitor_auto))
        .route("/api/v1/notebooks", post(notebooks::create))
        .route("/api/v1/notebooks/search", post(notebooks::search))
        .route(
            "/api/v1/notebooks/{id}",
            get(notebooks::get_one).patch(notebooks::update).delete(notebooks::delete),
        )
        .route("/api/v1/notebooks/{id}/clone", post(notebooks::clone))
        .route("/api/v1/notebooks/{id}/restore", post(notebooks::restore))
        .route("/api/v1/notebooks/{id}/favorite", axum::routing::put(notebooks::set_favorite))
        .route("/api/v1/dashboard-reports", get(dashboard_reports::list).post(dashboard_reports::create))
        .route("/api/v1/dashboard-reports/options", get(dashboard_reports::options))
        .route(
            "/api/v1/dashboard-reports/{id}",
            get(dashboard_reports::get_one).put(dashboard_reports::update).delete(dashboard_reports::delete),
        )
        .route("/api/v1/dashboard-reports/{id}/subscription", axum::routing::put(dashboard_reports::subscribe))
        .route("/api/v1/dashboard-reports/{id}/preview", get(dashboard_reports::preview))
        .route("/api/v1/dashboard-reports/{id}/send", post(dashboard_reports::send_now))
        .route("/api/v1/spreadsheets", post(sheets::create))
        .route("/api/v1/spreadsheets/search", post(sheets::search))
        .route("/api/v1/spreadsheets/{id}", get(sheets::get_one).patch(sheets::update).delete(sheets::delete))
        .route("/api/v1/dashboards/recent", get(dashboards::recent))
        .route("/api/v1/dashboards/delete", post(dashboards::delete))
        .route(
            "/api/v1/dashboards/{id}",
            get(dashboards::get_one).patch(dashboards::update),
        )
        .route("/api/v1/dashboards/{id}/clone", post(dashboards::clone))
        .route("/api/v1/dashboards/{id}/restore", post(dashboards::restore))
        .route(
            "/api/v1/dashboard-lists",
            get(dashboards::lists).post(dashboards::create_list),
        )
        .route(
            "/api/v1/dashboard-lists/{id}/items",
            post(dashboards::add_to_list),
        )
        .route(
            "/api/v1/monitors/summary",
            post(dashboards::monitor_summary),
        )
        .route("/api/v1/monitors", post(monitors::create))
        .route("/api/v1/monitors/search", post(monitors::search))
        .route("/api/v1/monitors/triggered", post(monitors::triggered))
        .route("/api/v1/monitors/bulk", post(monitors::bulk))
        .route("/api/v1/monitors/preview", post(monitors::preview))
        .route("/api/v1/monitors/quality", post(monitors::quality))
        .route(
            "/api/v1/monitors/{id}",
            get(monitors::get_one).put(monitors::update),
        )
        .route("/api/v1/monitors/{id}/clone", post(monitors::clone))
        .route("/api/v1/monitors/{id}/history", post(monitors::history))
        .route("/api/v1/downtimes", post(downtimes::create))
        .route("/api/v1/downtimes/search", post(downtimes::search))
        .route("/api/v1/downtimes/{id}", delete(downtimes::cancel))
        .route("/api/v1/slos", post(slos::create))
        .route("/api/v1/slos/search", post(slos::search))
        .route(
            "/api/v1/slos/{id}",
            get(slos::get_one).put(slos::update).delete(slos::delete),
        )
        .route(
            "/api/v1/slo-corrections",
            get(slos::list_corrections).post(slos::create_correction),
        )
        .route(
            "/api/v1/slo-corrections/{id}",
            axum::routing::put(slos::update_correction).delete(slos::delete_correction),
        )
        .route("/api/v1/apm/spans/search", post(spans::search))
        .route("/api/v1/apm/spans/facets", post(spans::facets))
        .route("/api/v1/apm/spans/analytics", post(spans::analytics))
        .route("/api/v1/apm/spans/summary", post(spans::summary))
        .route("/api/v1/apm/spans/percentile", post(spans::percentile))
        .route("/api/v1/llm/overview", post(llm::overview))
        .route("/api/v1/llm/facets", post(llm::facets))
        .route("/api/v1/llm/traces/search", post(llm::search_traces))
        .route("/api/v1/llm/traces/{trace_id}", get(llm::trace))
        .route("/api/v1/llm/evaluations", post(llm::evaluations))
        .route("/api/v1/ci/executions", post(ci::executions))
        .route("/api/v1/ci/executions/facets", post(ci::facets))
        .route("/api/v1/ci/executions/charts", post(ci::charts))
        .route("/api/v1/ci/pipelines/{trace_id}", get(ci::pipeline))
        .route("/api/v1/ci/aggregations", post(ci::aggregations))
        .route("/api/v1/ci/overview", post(ci::overview))
        .route("/api/v1/ci/flaky", post(ci::flaky))
        .route(
            "/api/v1/ci/flaky/state",
            axum::routing::put(ci::set_flaky_state),
        )
        .route("/api/v1/ci/dora", post(ci::dora))
        .route("/api/v1/ci/repositories", get(ci::repositories))
        .route("/api/v1/ci/gitlab", get(gitlab_ci::get_gitlab).put(gitlab_ci::put_gitlab).delete(gitlab_ci::delete_gitlab))
        .route("/api/v1/ci/gitlab/test", post(gitlab_ci::test_gitlab))
        .route("/api/v1/ci/gitlab/sync", post(gitlab_ci::sync_gitlab))
        .route("/api/v1/events/search", post(events::search))
        .route("/api/v1/events/fields", post(events::fields))
        .route("/api/v1/events/work-items", post(events::work_items))
        .route("/api/v1/events/work-items/{id}/attributes", axum::routing::put(event_settings::set_value))
        .route("/api/v1/events/correlators", get(event_settings::list_correlators).post(event_settings::create_correlator))
        .route("/api/v1/events/correlators/{id}", axum::routing::put(event_settings::update_correlator).delete(event_settings::delete_correlator))
        .route("/api/v1/events/maintenance-windows", get(event_settings::list_windows).post(event_settings::create_window))
        .route("/api/v1/events/maintenance-windows/{id}", delete(event_settings::delete_window))
        .route("/api/v1/events/work-item-attributes", get(event_settings::list_attributes).post(event_settings::create_attribute))
        .route("/api/v1/events/work-item-attributes/{id}", axum::routing::put(event_settings::update_attribute).delete(event_settings::delete_attribute))
        .route("/api/v1/service-checks", get(service_checks::list))
        .route("/api/v1/service-checks/detail", post(service_checks::detail))
        .route("/api/v1/watchdog/alerts", get(watchdog::alerts))
        .route("/api/v1/network/flows", post(network::flows))
        .route("/api/v1/network/dns", post(network::dns))
        .route("/api/v1/profiles/search", post(profiles::search))
        .route("/api/v1/profiles/flamegraph", post(profiles::flamegraph))
        .route("/api/v1/profiles/overview", post(profiles::overview))
        .route("/api/v1/profiles/insights", post(profiles::insights))
        .route(
            "/api/v1/profiles/insights/state",
            post(profiles::set_insight_state),
        )
        .route("/api/v1/fleet/agents", post(fleet::agents))
        .route("/api/v1/fleet/agent", post(fleet::agent))
        .route("/api/v1/fleet/configurations", post(fleet::configurations))
        .route("/api/v1/hosts/search", post(hosts::search))
        .route("/api/v1/hosts/{name}", post(hosts::detail))
        .route("/api/v1/hosts/{name}/metrics", post(hosts::metrics))
        .route("/api/v1/hosts/{name}/processes", post(hosts::processes))
        .route("/api/v1/hosts/{name}/pods", post(hosts::pods))
        .route("/api/v1/hosts/{name}/containers", post(hosts::containers))
        .route("/api/v1/infrastructure/catalog", post(catalog::search))
        .route("/api/v1/infrastructure/changes", post(changes::search))
        .route("/api/v1/infrastructure/cloud-map", post(cloud_map::cloud_map))
        .route("/api/v1/infrastructure/policies", post(resource_policies::create))
        .route("/api/v1/infrastructure/policies/search", post(resource_policies::search))
        .route("/api/v1/infrastructure/resource-changes", post(resource_changes::search))
        .route("/api/v1/cloud-cost/query", post(cloud_cost::query))
        .route("/api/v1/cloud-cost/tags", post(cloud_cost::tags))
        .route("/api/v1/cloud-cost/unit-costs", post(cloud_cost::unit_costs))
        .route("/api/v1/cloud-cost/commitments", post(cloud_cost::commitments))
        .route("/api/v1/cloud-cost/recommendations", get(cloud_cost_recommendations::recommendations))
        .route("/api/v1/code-security/summary", get(code_security::summary))
        .route("/api/v1/code-security/library-vulnerabilities", post(code_security::list_library_vulnerabilities))
        .route("/api/v1/code-security/advisories", post(code_security::list_advisories))
        .route("/api/v1/code-security/advisories/{id}", get(code_security::get_advisory))
        .route("/api/v1/code-security/findings", post(code_security::list_findings))
        .route("/api/v1/code-security/runtime-code-vulnerabilities", post(code_security::list_iast))
        .route("/api/v1/code-security/repositories", get(code_security::repositories))
        .route("/api/v1/code-security/inventory/libraries", post(code_security::inventory_libraries))
        .route("/api/v1/code-security/inventory/services", get(code_security::inventory_services))
        .route("/api/v1/code-security/rules", post(code_security::rules))
        .route("/api/v1/code-security/pull-requests", get(code_security::pull_requests))
        .route("/api/v1/code-security/triage", post(code_security::triage))
        .route("/api/v1/code-security/setup", get(code_security::setup))
        .route("/api/v1/code-security/gitlab", get(code_security::gitlab_import))
        .route("/api/v1/cloud-cost/budgets", get(datadog_api::cost::budget_summaries).put(datadog_api::cost::ui_save_budget))
        .route("/api/v1/cloud-cost/bill-configs", get(cloud_cost_bills::list))
        .route("/api/v1/cloud-cost/bill-configs/{provider}", post(cloud_cost_bills::create))
        .route("/api/v1/cloud-cost/bill-configs/{provider}/{id}", patch(cloud_cost_bills::set_enabled).delete(cloud_cost_bills::remove))
        .route("/api/v1/cloud-cost/budgets/{budget_id}", get(datadog_api::cost::ui_budget).delete(datadog_api::cost::ui_delete_budget))
        .route("/api/v1/infrastructure/policies/attributes", get(resource_policies::attributes))
        .route("/api/v1/infrastructure/policies/preview", post(resource_policies::preview))
        .route(
            "/api/v1/infrastructure/policies/{id}",
            get(resource_policies::get).put(resource_policies::update).delete(resource_policies::delete),
        )
        .route("/api/v1/tagging-policies", get(tagging_policies::list).post(tagging_policies::create))
        .route("/api/v1/tagging-policies/coverage", get(tagging_policies::coverage))
        .route("/api/v1/tagging-policies/{id}", get(tagging_policies::get).put(tagging_policies::update).delete(tagging_policies::delete))
        .route("/api/v1/provenance/resources", get(provenance::resources))
        .route("/api/v1/gpu/search", post(gpu::search))
        .route("/api/v1/gpu/timeseries", post(gpu::timeseries))
        .route("/api/v1/serverless/functions", post(serverless::search))
        .route("/api/v1/serverless/timeseries", post(serverless::timeseries))
        .route("/api/v1/serverless/invocations", post(serverless::invocations))
        .route("/api/v1/sql/schema", get(sql_editor::schema))
        .route("/api/v1/sql/templates", get(sql_editor::templates))
        .route("/api/v1/sql/run", post(sql_editor::run))
        .route("/api/v1/sql/queries", get(sql_editor::list_queries).post(sql_editor::create_query))
        .route("/api/v1/sql/queries/{id}", axum::routing::put(sql_editor::update_query).delete(sql_editor::delete_query))
        .route("/api/v1/databases/search", post(databases::search))
        .route("/api/v1/databases/instance", post(databases::instance))
        .route("/api/v1/data-jobs/search", post(data_jobs::search))
        .route("/api/v1/data-streams/map", post(data_streams::map))
        .route("/api/v1/data-streams/measure", post(data_streams::measure))
        .route("/api/v1/data-streams/node", post(data_streams::node))
        .route("/api/v1/data-streams/kafka", post(kafka_console::console))
        .route("/api/v1/orchestration/search", post(kubernetes::search))
        .route("/api/v1/kubernetes/clusters", get(kubernetes_integration::clusters))
        .route("/api/v1/kubernetes/autoscaling", get(kubernetes_autoscaling::overview))
        .route("/api/v1/kubernetes/remediation", get(kubernetes_remediation::list))
        .route("/api/v1/kubernetes/rollouts", get(kubernetes_rollouts::list))
        .route("/api/v1/kubernetes/autoscaling/settings", axum::routing::put(kubernetes_autoscaling::update_settings))
        .route("/api/v1/kubernetes/autoscaling/profiles", post(kubernetes_autoscaling::create_profile))
        .route("/api/v1/kubernetes/autoscaling/profiles/{id}", axum::routing::put(kubernetes_autoscaling::update_profile).delete(kubernetes_autoscaling::delete_profile))
        .route(
            "/api/v1/orchestration/resources/{*uid}",
            get(kubernetes::detail),
        )
        .route("/api/v1/me", get(identity::me).patch(identity::update_me))
        .route("/api/v1/users/search", post(identity::search_users))
        .route("/api/v1/users/invite", post(identity::invite))
        .route("/api/v1/users/{id}", patch(identity::update_user))
        .route("/api/v1/roles", get(identity::roles))
        .route("/api/v1/teams", post(identity::create_team))
        .route("/api/v1/teams/search", post(identity::search_teams))
        .route(
            "/api/v1/saml/mappings",
            get(identity::mappings).post(identity::create_mapping),
        )
        .route(
            "/api/v1/saml/mappings/{id}",
            delete(identity::delete_mapping),
        )
        .route("/api/v1/users/{id}/login-link", post(identity::login_link))
        .route("/api/v1/audit", get(identity::audit_trail))
        .route("/api/v1/auth/config", get(auth::config))
        .route("/api/v1/auth/login", post(auth::login))
        .route("/api/v1/auth/mfa/verify", post(auth::mfa_verify))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route(
            "/api/v1/auth/link/{token}",
            get(auth::link_info).post(auth::accept_link),
        )
        .route("/api/v1/auth/sso/discover", post(sso::discover_sso))
        .route("/api/v1/auth/saml/{org}/metadata", get(sso::saml_metadata))
        .route("/api/v1/auth/saml/{org}/login", get(sso::saml_login))
        .route("/api/v1/auth/saml/{org}/acs", post(sso::saml_acs))
        .route("/api/v1/auth/oidc/{org}/login", get(sso::oidc_login))
        .route("/api/v1/auth/oidc/{org}/callback", get(sso::oidc_callback))
        .route("/api/v1/me/logout-all", post(auth::logout_all))
        .route("/api/v1/me/password", post(auth::change_password))
        .route("/api/v1/me/security", get(auth::security))
        .route("/api/v1/me/sessions", get(auth::sessions))
        .route("/api/v1/me/sessions/{id}", delete(auth::revoke_session))
        .route("/api/v1/me/mfa/setup", post(auth::mfa_setup))
        .route("/api/v1/me/mfa/enable", post(auth::mfa_enable))
        .route("/api/v1/me/mfa/disable", post(auth::mfa_disable))
        .route("/api/v1/me/orgs", get(auth::my_orgs))
        .route("/api/v1/me/switch-org", post(auth::switch_org))
        .route(
            "/api/v1/instance/orgs",
            get(instance::list_orgs).post(instance::create_org),
        )
        .route(
            "/api/v1/instance/orgs/{id}",
            patch(instance::update_org).delete(instance::delete_org),
        )
        .route("/api/v1/instance/audit", get(instance::audit))
        .route(
            "/api/v1/instance/orgs/{id}/limits",
            patch(instance::update_limits),
        )
        .route(
            "/api/v1/logs/indexes",
            get(log_indexes::list).post(log_indexes::create),
        )
        .route("/api/v1/logs/indexes/reorder", post(log_indexes::reorder))
        .route(
            "/api/v1/logs/indexes/{id}",
            axum::routing::put(log_indexes::update).delete(log_indexes::delete),
        )
        .route(
            "/api/v1/logs/pipelines",
            get(log_pipelines::list).post(log_pipelines::create),
        )
        .route("/api/v1/logs/pipelines/reorder", post(log_pipelines::reorder))
        .route("/api/v1/logs/pipelines/test", post(log_pipelines::test))
        .route("/api/v1/logs/pipelines/usage", get(logs_config::pipelines_usage))
        .route("/api/v1/logs/custom-destinations", get(logs_config::list_destinations).post(logs_config::create_destination))
        .route(
            "/api/v1/logs/custom-destinations/{id}",
            axum::routing::put(logs_config::update_destination).patch(logs_config::set_destination_enabled).delete(logs_config::delete_destination),
        )
        .route("/api/v1/logs/custom-destinations/{id}/test", post(logs_config::test_destination))
        .route("/api/v1/logs/flex-settings", get(logs_config::get_flex).put(logs_config::update_flex))
        .route("/api/v1/logs/pipelines/grok", post(log_pipelines::grok))
        .route(
            "/api/v1/logs/pipelines/{id}",
            axum::routing::put(log_pipelines::update)
                .patch(log_pipelines::set_enabled)
                .delete(log_pipelines::delete),
        )
        .route(
            "/api/v1/logs/pipeline-library",
            get(log_pipelines::library_list),
        )
        .route(
            "/api/v1/logs/pipeline-library/{id}/install",
            post(log_pipelines::install),
        )
        .route(
            "/api/v1/logs/metrics",
            get(log_metrics::list).post(log_metrics::create),
        )
        .route(
            "/api/v1/logs/metrics/{id}",
            axum::routing::put(log_metrics::update).delete(log_metrics::delete),
        )
        .route(
            "/api/v1/logs/restriction-queries",
            get(log_restrictions::list).post(log_restrictions::create),
        )
        .route(
            "/api/v1/logs/restriction-queries/preview",
            post(log_restrictions::preview),
        )
        .route(
            "/api/v1/logs/restriction-queries/{id}",
            axum::routing::put(log_restrictions::update).delete(log_restrictions::delete),
        )
        .route(
            "/api/v1/logs/restriction-queries/{id}/roles",
            post(log_restrictions::assign_role),
        )
        .route(
            "/api/v1/logs/restriction-queries/{id}/roles/{role_id}",
            delete(log_restrictions::unassign_role),
        )
        .route(
            "/api/v1/logs/restriction-queries/{id}/teams",
            post(log_restrictions::assign_team),
        )
        .route(
            "/api/v1/logs/restriction-queries/{id}/teams/{handle}",
            delete(log_restrictions::unassign_team),
        )
        .route("/api/v1/sensitive-data-scanner", get(sensitive_data_scanner::get_configuration))
        .route("/api/v1/sensitive-data-scanner/standard-patterns", get(sensitive_data_scanner::standard_patterns))
        .route("/api/v1/sensitive-data-scanner/test", post(sensitive_data_scanner::test))
        .route("/api/v1/sensitive-data-scanner/groups", post(sensitive_data_scanner::create_group))
        .route("/api/v1/sensitive-data-scanner/group-order", axum::routing::put(sensitive_data_scanner::reorder_groups))
        .route(
            "/api/v1/sensitive-data-scanner/groups/{id}",
            axum::routing::put(sensitive_data_scanner::update_group).delete(sensitive_data_scanner::delete_group),
        )
        .route("/api/v1/sensitive-data-scanner/groups/{id}/rule-order", axum::routing::put(sensitive_data_scanner::reorder_rules))
        .route("/api/v1/sensitive-data-scanner/rules", post(sensitive_data_scanner::create_rule))
        .route(
            "/api/v1/sensitive-data-scanner/rules/{id}",
            axum::routing::put(sensitive_data_scanner::update_rule).delete(sensitive_data_scanner::delete_rule),
        )
        .route(
            "/api/v1/logs/standard-attributes",
            get(standard_attributes::list)
                .post(standard_attributes::create)
                .delete(standard_attributes::reset),
        )
        .route(
            "/api/v1/logs/standard-attributes/{path}",
            axum::routing::put(standard_attributes::update).delete(standard_attributes::delete),
        )
        .route(
            "/api/v1/reference-tables",
            get(reference_tables::list)
                .post(reference_tables::create)
                .layer(axum::extract::DefaultBodyLimit::max(reference_tables::MAX_BODY_BYTES)),
        )
        .route(
            "/api/v1/reference-tables/{name}",
            get(reference_tables::get_one)
                .put(reference_tables::replace)
                .delete(reference_tables::delete)
                .layer(axum::extract::DefaultBodyLimit::max(reference_tables::MAX_BODY_BYTES)),
        )
        .route("/api/v1/status-pages", get(status_pages::list).post(status_pages::create))
        .route(
            "/api/v1/status-pages/{id}",
            get(status_pages::get_one).put(status_pages::update).delete(status_pages::delete),
        )
        .route("/api/v1/status-pages/{id}/notices", post(status_pages::create_notice))
        .route("/api/v1/monitors/{id}/status-page-components", get(status_pages::monitor_components))
        .route(
            "/api/v1/status-pages/{id}/notices/{notice_id}",
            axum::routing::delete(status_pages::delete_notice),
        )
        .route(
            "/api/v1/status-pages/{id}/notices/{notice_id}/updates",
            post(status_pages::update_notice),
        )
        .route("/api/v1/synthetics/locations", get(synthetics::locations))
        .route("/api/v1/rum/applications", get(rum::list_applications).post(rum::create_application))
        .route("/api/v1/rum/applications/{id}", get(rum::get_application).put(rum::update_application).delete(rum::delete_application))
        .route("/api/v1/rum/events/search", post(rum::search_events))
        .route("/api/v1/rum/facets", post(rum::facets))
        .route("/api/v1/rum/summary", post(rum::summary))
        .route("/api/v1/product-analytics/report", post(rum_analytics::report))
        .route("/api/v1/rum/replay/sessions/{id}", post(rum_replay::session_replay))
        .route("/api/v1/rum/replay/sessions/{id}/watched", axum::routing::put(rum_replay::watched))
        .route("/api/v1/rum/replay/history", get(rum_replay::history))
        .route("/api/v1/rum/replay/playlists", get(rum_replay::list_playlists).post(rum_replay::create_playlist))
        .route("/api/v1/rum/replay/playlists/{id}", get(rum_replay::get_playlist).put(rum_replay::update_playlist).delete(rum_replay::delete_playlist))
        .route("/api/v1/rum/replay/playlists/{id}/sessions", post(rum_replay::add_session))
        .route("/api/v1/rum/replay/playlists/{id}/sessions/{session_id}", axum::routing::delete(rum_replay::remove_session))
        .route("/api/v1/rum/replay/heatmap", post(rum_replay::heatmap))
        .route("/api/v1/security/overview", get(security_overview::overview))
        .route("/api/v1/security/inbox", get(security_overview::inbox))
        .route("/api/v1/security/feed", get(security_feed::feed))
        .route("/api/v1/security/rules", get(security_rules::list).post(security_rules::create))
        .route("/api/v1/security/rules/{id}", get(security_rules::get).put(security_rules::update).delete(security_rules::delete))
        .route("/api/v1/security/rules/{id}/enabled", axum::routing::put(security_rules::set_enabled))
        .route("/api/v1/security/suppressions", get(security_suppressions::list).post(security_suppressions::create))
        .route("/api/v1/security/suppressions/{id}", axum::routing::put(security_suppressions::update).delete(security_suppressions::delete))
        .route("/api/v1/security/signals/search", post(security_signals::search))
        .route("/api/v1/security/signals/bulk", post(security_signals::bulk))
        .route("/api/v1/security/signals/{id}", get(security_signals::get))
        .route("/api/v1/security/signals/{id}/state", axum::routing::put(security_signals::state))
        .route("/api/v1/security/signals/{id}/assignee", axum::routing::put(security_signals::assignee))
        .route("/api/v1/security/siem/packs", get(security_siem::packs))
        .route("/api/v1/security/siem/packs/{id}", axum::routing::put(security_siem::set_pack))
        .route("/api/v1/security/siem/overview", post(security_siem::overview))
        .route("/api/v1/cloud-security/summary", get(cloud_security::summary))
        .route("/api/v1/workload-protection/summary", get(workload_protection::summary))
        .route("/api/v1/workload-protection/events", post(workload_protection::events))
        .route("/api/v1/workload-protection/findings", get(workload_protection::findings))
        .route("/api/v1/workload-protection/agents", get(workload_protection::agents))
        .route("/api/v1/workload-protection/policies", get(workload_protection::list_policies).post(workload_protection::create_policy))
        .route("/api/v1/workload-protection/policies/download", get(workload_protection::download))
        .route("/api/v1/workload-protection/policies/{id}", axum::routing::patch(workload_protection::update_policy).delete(workload_protection::delete_policy))
        .route("/api/v1/workload-protection/agent-rules", get(workload_protection::list_rules).post(workload_protection::create_rule))
        .route("/api/v1/workload-protection/agent-rules/{id}", axum::routing::patch(workload_protection::update_rule).delete(workload_protection::delete_rule))
        .route("/api/v1/integrations/gcp/setup", get(gcp_integration::setup))
        .route("/api/v1/integrations/gcp/accounts", get(gcp_integration::list_accounts).post(gcp_integration::create_account))
        .route("/api/v1/integrations/gcp/accounts/{id}", axum::routing::patch(gcp_integration::update_account).delete(gcp_integration::delete_account))
        .route("/api/v1/integrations/gcp/accounts/{id}/status", get(gcp_integration::account_status))
        .route("/api/v1/integrations/azure/accounts", get(azure_integration::list_accounts).post(azure_integration::create_account))
        .route("/api/v1/integrations/azure/accounts/{id}", axum::routing::put(azure_integration::update_account).delete(azure_integration::delete_account))
        .route("/api/v1/integrations/azure/accounts/{id}/status", get(azure_integration::account_status))
        .route("/api/v1/integrations/azure/accounts/{id}/entra-logs", get(entra_logs::get_entra_logs).put(entra_logs::put_entra_logs))
        .route("/api/v1/integrations/azure/accounts/{id}/entra-logs/test", axum::routing::post(entra_logs::test_entra_logs))
        .route("/api/v1/integrations/authentik", get(authentik_integration::get_authentik).put(authentik_integration::put_authentik).delete(authentik_integration::delete_authentik))
        .route("/api/v1/integrations/vanta", get(vanta_integration::get_vanta).put(vanta_integration::put_vanta).delete(vanta_integration::delete_vanta))
        .route("/api/v1/integrations/vanta/test", post(vanta_integration::test_vanta))
        .route("/api/v1/integrations/vanta/preview", post(vanta_integration::preview_vanta))
        .route("/api/v1/integrations/vanta/sync", post(vanta_integration::sync_vanta))
        .route("/api/v1/integrations/authentik/test", axum::routing::post(authentik_integration::test_authentik))
        .route("/api/v1/integrations/authentik/sync", axum::routing::post(authentik_integration::sync_authentik))
        .route("/api/v1/connectors", get(connectors::list_connectors))
        .route("/api/v1/connectors/{id}", get(connectors::get_connector))
        .route("/api/v1/connectors/{id}/connections", get(connectors::list_connections).post(connectors::create_connection))
        .route("/api/v1/connectors/{id}/connections/{connection}", axum::routing::put(connectors::update_connection).delete(connectors::delete_connection))
        .route("/api/v1/connectors/{id}/connections/{connection}/sync", axum::routing::post(connectors::sync_connection))
        .route("/api/v1/connectors/{id}/test", axum::routing::post(connectors::test_connection))
        .route("/api/v1/connectors/{id}/push", axum::routing::post(connectors::create_push))
        .route("/api/v1/connectors/{id}/oauth", axum::routing::post(connector_oauth::start))
        .route("/api/v1/public/connectors/oauth/callback", get(connector_oauth::callback))
        .route("/api/v1/integrations/fleetdm", get(fleetdm_integration::get_fleetdm).put(fleetdm_integration::put_fleetdm).delete(fleetdm_integration::delete_fleetdm))
        .route("/api/v1/integrations/fleetdm/test", axum::routing::post(fleetdm_integration::test_fleetdm))
        .route("/api/v1/integrations/fleetdm/sync", axum::routing::post(fleetdm_integration::sync_fleetdm))
        .route(
            "/api/v1/integrations/gitlab-audit-events",
            get(gitlab_audit_integration::get_gitlab_audit).put(gitlab_audit_integration::put_gitlab_audit).delete(gitlab_audit_integration::delete_gitlab_audit),
        )
        .route("/api/v1/integrations/gitlab-audit-events/test", axum::routing::post(gitlab_audit_integration::test_gitlab_audit))
        .route("/api/v1/integrations/gitlab-audit-events/sync", axum::routing::post(gitlab_audit_integration::sync_gitlab_audit))
        .route(
            "/api/v1/integrations/google-workspace",
            get(google_workspace_integration::get_google_workspace).put(google_workspace_integration::put_google_workspace).delete(google_workspace_integration::delete_google_workspace),
        )
        .route("/api/v1/integrations/google-workspace/test", axum::routing::post(google_workspace_integration::test_google_workspace))
        .route("/api/v1/integrations/google-workspace/sync", axum::routing::post(google_workspace_integration::sync_google_workspace))
        .route("/api/v1/integrations/installed", get(integration_installs::list))
        .route("/api/v1/integrations/checks/{check}/hosts", get(fleet::integration_hosts))
        .route("/api/v1/integrations/{id}/install", axum::routing::put(integration_installs::install).delete(integration_installs::uninstall))
        .route("/api/v1/integrations/aws/setup", get(aws_integration::setup))
        .route("/api/v1/integrations/aws/external-id", axum::routing::post(aws_integration::external_id))
        .route("/api/v1/integrations/aws/accounts", get(aws_integration::list_accounts).post(aws_integration::create_account))
        .route("/api/v1/integrations/aws/accounts/{id}/status", get(aws_integration::account_status))
        .route("/api/v1/integrations/aws/accounts/{id}", get(aws_integration::get_account).patch(aws_integration::update_account).delete(aws_integration::delete_account))
        .route("/api/v1/apm/settings/overview", get(apm_settings::overview))
        .route("/api/v1/apm/settings/volume", get(apm_settings::volume))
        .route("/api/v1/apm/settings/ingestion", get(apm_settings::ingestion))
        .route("/api/v1/apm/settings/defaults", get(apm_settings::get_defaults).put(apm_settings::update_defaults))
        .route("/api/v1/apm/settings/retention-filters", get(apm_settings::list_filters).post(apm_settings::create_filter))
        .route("/api/v1/apm/settings/retention-filters/{id}", axum::routing::put(apm_settings::update_filter).delete(apm_settings::delete_filter))
        .route("/api/v1/apm/settings/retention-filters-order", axum::routing::put(apm_settings::reorder_filters))
        .route("/api/v1/apm/settings/metrics", get(apm_settings::list_metrics).post(apm_settings::create_metric))
        .route("/api/v1/apm/settings/metrics/{id}", axum::routing::patch(apm_settings::update_metric).delete(apm_settings::delete_metric))
        .route("/api/v1/apm/settings/pipelines", get(apm_settings::list_pipelines).post(apm_settings::create_pipeline))
        .route("/api/v1/apm/settings/pipelines/{id}", axum::routing::put(apm_settings::update_pipeline).delete(apm_settings::delete_pipeline))
        .route("/api/v1/ai-guard/settings", get(ai_guard::settings).put(ai_guard::update_settings))
        .route("/api/v1/ai-guard/summary", post(ai_guard::summary))
        .route("/api/v1/ai-guard/evaluations", post(ai_guard::evaluations))
        .route("/api/v1/ai-guard/evaluations/{id}", get(ai_guard::evaluation))
        .route("/api/v1/ai-guard/playground", post(ai_guard::playground))
        .route("/api/v1/ai-guard/discover", post(ai_guard::discover))
        .route("/api/v1/ai-guard/categories", get(ai_guard::categories))
        .route("/api/v1/logs/translate", post(log_migration::translate))
        .route("/api/v1/logs/imports", get(log_migration::list).post(log_migration::create))
        .route("/api/v1/logs/imports/{id}", get(log_migration::get_one).delete(log_migration::delete))
        .route("/api/v1/logs/imports/{id}/migrate", post(log_migration::migrate))
        .route("/api/v1/me/preferences", get(personal::get_preferences).put(personal::set_preferences))
        .route("/api/v1/me/email-subscriptions", get(personal::email_subscriptions))
        .route("/api/v1/me/email-subscriptions/reports/{id}", delete(personal::unsubscribe_report))
        .route("/api/v1/me/verify-email", post(personal::send_verification))
        .route("/api/v1/auth/verify-email/{token}", get(personal::verify))
        .route("/api/v1/appsec/traces", post(appsec::traces))
        .route("/api/v1/appsec/attackers", post(appsec::attackers))
        .route("/api/v1/appsec/users", post(appsec::users))
        .route("/api/v1/appsec/findings", get(appsec::findings))
        .route("/api/v1/appsec/endpoints", get(appsec::endpoints))
        .route("/api/v1/appsec/services", get(appsec::services))
        .route("/api/v1/appsec/overview", post(appsec::overview))
        .route("/api/v1/appsec/business-logic", get(appsec::business_logic))
        .route("/api/v1/appsec/denylist", get(appsec::denylist).post(appsec::block))
        .route("/api/v1/appsec/denylist/{kind}/{value}", axum::routing::delete(appsec::unblock))
        .route("/api/v1/appsec/policies", get(appsec::policies))
        .route("/api/v1/appsec/waf/{kind}", get(appsec::waf_list).post(appsec::waf_create))
        .route("/api/v1/appsec/waf/{kind}/{id}", axum::routing::put(appsec::waf_update).delete(appsec::waf_delete))
        .route("/api/v1/appsec/settings/{key}", get(appsec::setting).put(appsec::set_setting))
        .route("/api/v1/cloud-security/misconfigurations", post(cloud_security::misconfigurations))
        .route("/api/v1/cloud-security/scans", get(cloud_posture::scans).post(cloud_posture::scan_now))
        .route("/api/v1/cloud-security/vulnerabilities", post(cloud_security::vulnerabilities))
        .route("/api/v1/cloud-security/vulnerabilities/explore", post(cloud_security::explore_vulnerabilities))
        .route("/api/v1/cloud-security/resources", get(cloud_security::resources))
        .route("/api/v1/cloud-security/packages", get(cloud_security::packages))
        .route("/api/v1/cloud-security/cves", get(cloud_security::cves))
        .route("/api/v1/synthetics/tests/{id}/results/{result_id}/artifacts/{name}", get(synthetics_browser::artifact))
        .route("/api/v1/synthetics/ai-testing/jobs", post(ai_testing::start_job))
        .route("/api/v1/synthetics/ai-testing/proposals/search", post(ai_testing::search_proposals))
        .route("/api/v1/synthetics/ai-testing/proposals/accept", post(ai_testing::accept))
        .route("/api/v1/synthetics/ai-testing/proposals/reject", post(ai_testing::reject))
        .route("/api/v1/synthetics/ai-testing/profiles", get(ai_testing::list_profiles).post(ai_testing::create_profile))
        .route("/api/v1/synthetics/ai-testing/profiles/{id}", delete(ai_testing::delete_profile).put(ai_testing::update_profile))
        .route("/api/v1/synthetics/suites", post(synthetics_suites::create_suite))
        .route("/api/v1/synthetics/suites/search", post(synthetics_suites::search_suites))
        .route(
            "/api/v1/synthetics/suites/{id}",
            get(synthetics_suites::get_suite).put(synthetics_suites::update_suite).delete(synthetics_suites::delete_suite),
        )
        .route("/api/v1/synthetics/results/search", post(synthetics_explorer::search_results))
        .route("/api/v1/synthetics/coverage", post(synthetics_explorer::coverage))
        .route("/api/v1/synthetics/settings", get(synthetics_settings::get_settings).put(synthetics_settings::update_settings))
        .route("/api/v1/synthetics/variables", get(synthetics_settings::list_variables).post(synthetics_settings::create_variable))
        .route(
            "/api/v1/synthetics/variables/{id}",
            axum::routing::put(synthetics_settings::update_variable).delete(synthetics_settings::delete_variable),
        )
        .route("/api/v1/synthetics/tests", post(synthetics::create))
        .route("/api/v1/synthetics/tests/search", post(synthetics::search))
        .route(
            "/api/v1/synthetics/tests/{id}",
            get(synthetics::get_one).put(synthetics::update).delete(synthetics::delete),
        )
        .route("/api/v1/synthetics/tests/{id}/run", post(synthetics::run_now))
        .route("/api/v1/synthetics/tests/{id}/results", post(synthetics::results))
        .route("/api/v1/synthetics/tests/{id}/results/{result_id}", get(synthetics::result))
        .route("/api/v1/synthetics/try", post(synthetics::try_request))
        .route("/api/v1/scorecards", get(scorecards::get_overview))
        .route("/api/v1/scorecards/setup", post(scorecards::setup))
        .route("/api/v1/scorecards/evaluate", post(scorecards::evaluate_now))
        .route("/api/v1/scorecards/rules", post(scorecards::create_rule))
        .route("/api/v1/scorecards/rules/{id}", axum::routing::put(scorecards::update_rule).delete(scorecards::delete_rule))
        .route("/api/v1/scorecards/rules/{id}/outcomes", post(scorecards::set_outcomes))
        .route("/api/v1/scorecards/services/{service}/metadata", axum::routing::put(scorecards::update_metadata))
        .route("/api/v1/feature-flags", get(feature_flags::list).post(feature_flags::create))
        .route("/api/v1/feature-flags/history", get(feature_flags::history))
        .route("/api/v1/feature-flags/environments", get(feature_flags::list_environments).post(feature_flags::create_environment))
        .route(
            "/api/v1/feature-flags/environments/{id}",
            axum::routing::put(feature_flags::update_environment_settings).delete(feature_flags::delete_environment),
        )
        .route(
            "/api/v1/feature-flags/{id}",
            get(feature_flags::get_one).put(feature_flags::update).delete(feature_flags::delete),
        )
        .route("/api/v1/feature-flags/{id}/history", get(feature_flags::flag_history))
        .route("/api/v1/feature-flags/{id}/environments/{environment_id}", axum::routing::put(feature_flags::update_environment))
        .route("/api/v1/portal/connectors", get(portal_home::get_connectors))
        .route("/api/v1/portal/connectors/{provider}", axum::routing::put(portal_home::put_connector).delete(portal_home::delete_connector))
        .route("/api/v1/portal/connectors/{provider}/test", post(portal_home::test_connector))
        .route("/api/v1/portal/identities", get(portal_home::get_identities).put(portal_home::put_identities))
        .route("/api/v1/portal/home/prs", get(portal_home::pull_requests))
        .route("/api/v1/portal/home/tickets", get(portal_home::tickets))
        .route("/api/v1/portal/home/entities", get(portal_home::entities))
        .route("/api/v1/portal/favorites/{entity}", axum::routing::put(portal_home::add_favorite).delete(portal_home::remove_favorite))
        .route("/api/v1/portal/apps", get(portal_home::get_apps).post(portal_home::create_app))
        .route("/api/v1/portal/apps/{id}", axum::routing::put(portal_home::update_app).delete(portal_home::delete_app))
        .route("/api/v1/portal/sources", get(portal_home::get_sources))
        .route("/api/v1/portal/surveys", get(portal_surveys::list_surveys).post(portal_surveys::create_survey))
        .route(
            "/api/v1/portal/surveys/{id}",
            get(portal_surveys::get_survey).put(portal_surveys::update_survey).delete(portal_surveys::delete_survey),
        )
        .route("/api/v1/portal/surveys/{id}/form", get(portal_surveys::survey_form))
        .route("/api/v1/portal/surveys/{id}/responses", get(portal_surveys::list_responses).post(portal_surveys::submit_response))
        .route("/api/v1/portal/surveys/{id}/results", get(portal_surveys::survey_results))
        .route("/api/v1/portal/actions", get(portal_actions::list_actions).post(portal_actions::create_action))
        .route(
            "/api/v1/portal/actions/{id}",
            get(portal_actions::get_action).put(portal_actions::update_action).delete(portal_actions::delete_action),
        )
        .route("/api/v1/portal/actions/{id}/runs", get(portal_actions::list_runs).post(portal_actions::run_action))
        .route("/api/v1/workflows", get(workflows::list_workflows).post(workflows::create_workflow))
        .route(
            "/api/v1/workflows/{id}",
            get(workflows::get_workflow).put(workflows::update_workflow).delete(workflows::delete_workflow),
        )
        .route("/api/v1/workflows/{id}/publish", post(workflows::publish_workflow))
        .route("/api/v1/workflows/{id}/unpublish", post(workflows::unpublish_workflow))
        .route("/api/v1/workflows/{id}/token", post(workflows::create_token))
        .route("/api/v1/workflows/{id}/trigger", post(workflows::trigger_workflow))
        .route("/api/v1/workflows/{id}/runs", get(workflows::list_runs).post(workflows::run_workflow))
        .route("/api/v1/workflows/{id}/runs/{run}", get(workflows::get_run))
        .route("/api/v1/workflows/{id}/runs/{run}/cancel", post(workflows::cancel_run))
        .route("/api/v1/apps", get(apps::list_apps).post(apps::create_app))
        .route("/api/v1/apps/{id}", get(apps::get_app).put(apps::update_app).delete(apps::delete_app))
        .route("/api/v1/apps/{id}/run", post(apps::run_app))
        .route("/api/v1/portal/catalog", post(portal_catalog::catalog))
        .route("/api/v1/portal/entities", get(portal_catalog::list_entities).post(portal_catalog::upsert_entity))
        .route("/api/v1/portal/entities/import", post(portal_catalog::import_entities))
        .route(
            "/api/v1/portal/entities/{id}",
            get(portal_catalog::get_entity).put(portal_catalog::update_entity).delete(portal_catalog::delete_entity),
        )
        .route("/api/v1/portal/reports/teams", post(portal_reports::teams))
        .route("/api/v1/portal/reports/scorecards", post(portal_reports::scorecards))
        .route(
            "/api/v1/portal/reports/dashboards",
            get(portal_reports::list_dashboards).put(portal_reports::set_dashboards),
        )
        // Needs no sign-in (auth::is_public); answers only for public pages or members of the page's org.
        .route("/api/v1/public/status-pages/{slug}", get(status_pages::get_public))
        .route(
            "/api/v1/org/data-settings",
            get(log_indexes::get_settings).patch(log_indexes::update_settings),
        )
        .route(
            "/api/v1/ingest-keys",
            get(ingest_keys::list).post(ingest_keys::create),
        )
        .route("/api/v1/ingest-keys/{id}", delete(ingest_keys::revoke))
        .route(
            "/api/v1/notification-channels",
            get(notifications::list).post(notifications::create),
        )
        .route(
            "/api/v1/notification-channels/{id}",
            delete(notifications::delete),
        )
        .route("/api/v1/integrations/slack", get(slack::overview))
        .route("/api/v1/integrations/slack/accounts", post(slack::connect))
        .route("/api/v1/integrations/slack/accounts/{id}", delete(slack::disconnect))
        .route("/api/v1/integrations/slack/accounts/{id}/conversations", get(slack::conversations))
        .route("/api/v1/integrations/slack/accounts/{id}/channels", post(slack::add_channel))
        .route("/api/v1/integrations/slack/channels/{id}", patch(slack::edit_channel).delete(slack::remove_channel))
        .route("/api/v1/integrations/slack/channels/{id}/test", post(slack::test_channel))
        .route("/api/v1/integrations/slack/oauth", post(slack::oauth_start))
        .route("/api/v1/public/slack/oauth/callback", get(slack::oauth_callback))
        .route("/api/v1/public/slack/interactive", post(slack::interactive))
        .route("/api/v1/public/slack/commands", post(slack_app::commands))
        .route("/api/v1/public/slack/events", post(slack_app::events))
        // Signed single-use links of On-Call emails (no sign-in; the token names org, page and responder).
        .route("/api/v1/public/on-call/actions", get(on_call_links::confirm).post(on_call_links::act))
        .route(
            "/api/v1/notification-deliveries",
            get(notifications::deliveries),
        )
        .route(
            "/api/v1/monitors/test-notification",
            post(notifications::test),
        )
        .route("/api/v1/on-call/schedules", get(on_call::list_schedules).post(on_call::create_schedule))
        .route("/api/v1/on-call/schedules/preview", post(on_call::preview_schedule))
        .route(
            "/api/v1/on-call/schedules/{id}",
            get(on_call::get_schedule).put(on_call::update_schedule).delete(on_call::delete_schedule),
        )
        .route("/api/v1/on-call/schedules/{id}/shifts", post(on_call::schedule_shifts))
        .route("/api/v1/on-call/schedules/{id}/overrides", post(on_call::create_override))
        .route("/api/v1/on-call/schedules/{id}/overrides/{override_id}", delete(on_call::delete_override))
        .route("/api/v1/on-call/my-shifts", post(on_call::my_shifts))
        .route("/api/v1/on-call/escalation-policies", get(on_call::list_policies).post(on_call::create_policy))
        .route(
            "/api/v1/on-call/escalation-policies/{id}",
            get(on_call::get_policy).put(on_call::update_policy).delete(on_call::delete_policy),
        )
        .route("/api/v1/on-call/teams", get(on_call::list_teams))
        .route("/api/v1/on-call/teams/{handle}/routing", axum::routing::put(on_call::set_routing))
        .route("/api/v1/on-call/pages", post(on_call::create_page))
        .route("/api/v1/on-call/pages/search", post(on_call::search_pages))
        .route("/api/v1/on-call/pages/{id}", get(on_call::get_page))
        .route("/api/v1/on-call/pages/{id}/acknowledge", post(on_call::acknowledge_page))
        .route("/api/v1/on-call/pages/{id}/resolve", post(on_call::resolve_page))
        .route("/api/v1/on-call/pages/{id}/reassign", post(on_call::reassign_page))
        .route("/api/v1/on-call/profile", get(on_call::get_profile).put(on_call::update_profile))
        .route("/api/v1/on-call/profile/test", post(on_call::test_profile))
        .route("/api/v1/on-call/analytics", post(on_call::analytics))
        .route(
            "/api/v1/logs/archives",
            get(archives::list).post(archives::create),
        )
        .route("/api/v1/logs/archives/test", post(archives::test))
        .route(
            "/api/v1/logs/archives/{id}",
            patch(archives::update).delete(archives::delete),
        )
        .route("/api/v1/logs/archives/{id}/runs", get(archives::runs))
        .route("/api/v1/logs/archives/{id}/run", post(archives::run_now))
        .route(
            "/api/v1/logs/archive-searches",
            get(archives::list_searches).post(archives::create_search),
        )
        .route(
            "/api/v1/logs/archive-searches/{id}",
            get(archives::get_search_detail).delete(archives::delete_search),
        )
        .route(
            "/api/v1/logs/rehydrations",
            get(archives::list_rehydrations).post(archives::create_rehydration),
        )
        .route(
            "/api/v1/logs/rehydrations/{id}",
            delete(archives::expire_rehydration),
        )
        .route(
            "/api/v1/me/app-keys",
            get(auth::app_keys).post(auth::create_app_key),
        )
        .route("/api/v1/me/app-keys/{id}", delete(auth::revoke_app_key))
        .route(
            "/api/v1/org/login-methods",
            get(sso::get_settings).put(sso::update_settings),
        )
        .route("/api/v1/incidents", post(incidents::declare))
        .route("/api/v1/incidents/search", post(incidents::search))
        .route(
            "/api/v1/incidents/{id}",
            get(incidents::get_one).patch(incidents::update),
        )
        .route(
            "/api/v1/incidents/{id}/timeline",
            get(incidents::timeline).post(incidents::add_note),
        )
        .route("/api/v1/incidents/{id}/impacts", post(incidents::add_impact))
        .route(
            "/api/v1/incidents/{id}/followups",
            post(incidents::add_followup),
        )
        .route(
            "/api/v1/incidents/{id}/followups/{followup_id}",
            patch(incidents::update_followup),
        )
        .route(
            "/api/v1/incidents/{id}/timeline/{event_id}",
            patch(incident_views::set_important),
        )
        .route(
            "/api/v1/incidents/{id}/responders",
            get(incident_views::responders).post(incident_views::add_responder),
        )
        .route(
            "/api/v1/incidents/{id}/responders/{user_id}",
            delete(incident_views::remove_responder),
        )
        .route(
            "/api/v1/incidents/{id}/pages",
            get(incident_views::pages).post(incident_views::create_page),
        )
        .route(
            "/api/v1/incidents/{id}/pages/{page_id}",
            patch(incident_views::update_page),
        )
        .route(
            "/api/v1/incidents/{id}/notifications",
            get(incident_views::notifications).post(incident_views::create_notification),
        )
        .route(
            "/api/v1/incidents/{id}/documents",
            get(incident_views::documents).post(incident_views::add_document),
        )
        .route(
            "/api/v1/incidents/{id}/documents/{doc_id}",
            delete(incident_views::remove_document),
        )
        .route(
            "/api/v1/incidents/{id}/postmortem",
            get(incident_views::postmortem)
                .post(incident_views::generate_postmortem)
                .put(incident_views::update_postmortem),
        )
}

#[cfg(test)]
mod tests {
    use super::ApiDoc;
    use utoipa::OpenApi;

    /// axum panics while building a router on a path it can't parse (`/:id` since axum 0.8): build them all here.
    #[test]
    fn every_route_path_parses() {
        let _ = super::router();
        let _ = super::datadog_api::router();
        let _ = super::mcp::router();
    }

    /// openapi-typescript keys operations by id, so two handlers with the same function name in
    /// different modules would silently merge their types on the web side.
    #[test]
    fn operation_ids_are_unique() {
        let doc = serde_json::to_value(ApiDoc::openapi()).unwrap();
        let mut seen = std::collections::HashSet::new();
        for item in doc["paths"].as_object().unwrap().values() {
            for op in item.as_object().unwrap().values() {
                if let Some(id) = op["operationId"].as_str() {
                    assert!(
                        seen.insert(id.to_string()),
                        "duplicate operationId {id}; set operation_id on one handler"
                    );
                }
            }
        }
    }

    /// utoipa keys schemas by type name, so two `pub struct Foo` in different route modules would
    /// silently replace each other in the spec.
    #[test]
    fn schema_type_names_are_unique() {
        let sources = [
            include_str!("apm.rs"),
            include_str!("apm_pods.rs"),
            include_str!("archives.rs"),
            include_str!("auth.rs"),
            include_str!("catalog.rs"),
            include_str!("changes.rs"),
            include_str!("ci.rs"),
            include_str!("gitlab_ci.rs"),
            include_str!("authentik_integration.rs"),
            include_str!("vanta_integration.rs"),
            include_str!("entra_logs.rs"),
            include_str!("connectors.rs"),
            include_str!("../connectors/mod.rs"),
            include_str!("../gitlab/security.rs"),
            include_str!("fleetdm_integration.rs"),
            include_str!("gitlab_audit_integration.rs"),
            include_str!("google_workspace_integration.rs"),
            include_str!("sso.rs"),
            include_str!("spans.rs"),
            include_str!("dashboards.rs"),
            include_str!("dashboard_reports.rs"),
            include_str!("sheets.rs"),
            include_str!("downtimes.rs"),
            include_str!("slos.rs"),
            include_str!("slo_math.rs"),
            include_str!("monitor_engine.rs"),
            include_str!("monitors.rs"),
            include_str!("notifications.rs"),
            include_str!("on_call.rs"),
            include_str!("on_call_escalation.rs"),
            include_str!("on_call_links.rs"),
            include_str!("on_call_schedule.rs"),
            include_str!("portal_action_steps.rs"),
            include_str!("portal_actions.rs"),
            include_str!("portal_surveys.rs"),
            include_str!("workflow_engine.rs"),
            include_str!("workflows.rs"),
            include_str!("apps.rs"),
            include_str!("health.rs"),
            include_str!("hosts.rs"),
            include_str!("gpu.rs"),
            include_str!("serverless.rs"),
            include_str!("sql_editor.rs"),
            include_str!("databases.rs"),
            include_str!("datadog_api/mod.rs"),
            include_str!("datadog_api/validate.rs"),
            include_str!("datadog_api/current_user.rs"),
            include_str!("datadog_api/slos.rs"),
            include_str!("datadog_api/slo_corrections.rs"),
            include_str!("datadog_api/dashboards.rs"),
            include_str!("datadog_api/dashboard_lists.rs"),
            include_str!("datadog_api/monitors.rs"),
            include_str!("datadog_api/downtimes.rs"),
            include_str!("datadog_api/users.rs"),
            include_str!("datadog_api/roles.rs"),
            include_str!("datadog_api/teams.rs"),
            include_str!("datadog_api/rum.rs"),
            include_str!("datadog_api/logs/indexes.rs"),
            include_str!("datadog_api/logs/archives.rs"),
            include_str!("datadog_api/logs/pipelines.rs"),
            include_str!("datadog_api/logs/metrics.rs"),
            include_str!("datadog_api/logs/restrictions.rs"),
            include_str!("datadog_api/sensitive_data_scanner.rs"),
            include_str!("datadog_api/logs/destinations.rs"),
            include_str!("logs_config.rs"),
            include_str!("datadog_api/keys.rs"),
            include_str!("datadog_api/permissions.rs"),
            include_str!("data_jobs.rs"),
            include_str!("data_streams.rs"),
            include_str!("kafka_console.rs"),
            include_str!("metric_inventory.rs"),
            include_str!("metric_rules.rs"),
            include_str!("derived_metrics.rs"),
            include_str!("deployment_gates.rs"),
            include_str!("pr_gates.rs"),
            include_str!("event_correlation.rs"),
            include_str!("event_settings.rs"),
            include_str!("service_checks.rs"),
            include_str!("watchdog.rs"),
            include_str!("events.rs"),
            include_str!("feature_flags.rs"),
            include_str!("fleet.rs"),
            include_str!("network.rs"),
            include_str!("assist.rs"),
            include_str!("assist_provider.rs"),
            include_str!("assist_runs.rs"),
            include_str!("assist_agents.rs"),
            include_str!("assist_usage.rs"),
            include_str!("assist_code.rs"),
            include_str!("notebooks.rs"),
            include_str!("profiles.rs"),
            include_str!("reference_tables.rs"),
            include_str!("resource_policies.rs"),
            include_str!("cloud_map.rs"),
            include_str!("code_security.rs"),
            include_str!("code_security_model.rs"),
            include_str!("resource_policy_rules.rs"),
            include_str!("provenance.rs"),
            include_str!("tagging_policies.rs"),
            include_str!("tagging_rules.rs"),
            include_str!("cloud_cost.rs"),
            include_str!("status_pages.rs"),
            include_str!("synthetics.rs"),
            include_str!("synthetics_exec.rs"),
            include_str!("synthetics_net.rs"),
            include_str!("synthetics_suites.rs"),
            include_str!("rum.rs"),
            include_str!("rum_analytics.rs"),
            include_str!("rum_replay.rs"),
            include_str!("cloud_security.rs"),
            include_str!("appsec.rs"),
            include_str!("log_migration.rs"),
            include_str!("personal.rs"),
            include_str!("ai_guard.rs"),
            include_str!("ai_guard_engine.rs"),
            include_str!("datadog_api/ai_guard.rs"),
            include_str!("cloud_security_rules.rs"),
            include_str!("security_catalog.rs"),
            include_str!("security_engine.rs"),
            include_str!("security_feed.rs"),
            include_str!("security_overview.rs"),
            include_str!("security_rules.rs"),
            include_str!("security_siem.rs"),
            include_str!("security_signals.rs"),
            include_str!("security_suppressions.rs"),
            include_str!("datadog_api/security_monitoring.rs"),
            include_str!("datadog_api/appsec.rs"),
            include_str!("workload_protection.rs"),
            include_str!("workload_catalog.rs"),
            include_str!("datadog_api/csm_threats.rs"),
            include_str!("apm_monitors.rs"),
            include_str!("apm_settings.rs"),
            include_str!("datadog_api/apm_config.rs"),
            include_str!("synthetics_explorer.rs"),
            include_str!("synthetics_settings.rs"),
            include_str!("scorecards.rs"),
            include_str!("portal_home.rs"),
            include_str!("portal_sources.rs"),
            include_str!("scorecard_rules.rs"),
            include_str!("portal_catalog.rs"),
            include_str!("portal_model.rs"),
            include_str!("portal_reports.rs"),
            include_str!("identity.rs"),
            include_str!("incidents.rs"),
            include_str!("incident_views.rs"),
            include_str!("ingest_keys.rs"),
            include_str!("instance.rs"),
            include_str!("kubernetes.rs"),
            include_str!("live.rs"),
            include_str!("llm.rs"),
            include_str!("llm_attrs.rs"),
            include_str!("llm_checks.rs"),
            include_str!("log_indexes.rs"),
            include_str!("log_pipelines.rs"),
            include_str!("log_metrics.rs"),
            include_str!("log_restrictions.rs"),
            include_str!("sensitive_data_scanner.rs"),
            include_str!("standard_attributes.rs"),
            include_str!("../standard_attributes.rs"),
            include_str!("logs.rs"),
            include_str!("metrics.rs"),
            include_str!("metrics/dashboard.rs"),
        ];
        let mut seen = std::collections::HashSet::new();
        for src in sources {
            for line in src.lines() {
                let Some(rest) = line
                    .strip_prefix("pub struct ")
                    .or_else(|| line.strip_prefix("pub enum "))
                else {
                    continue;
                };
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                assert!(
                    seen.insert(name.clone()),
                    "type name {name} is defined in two route modules"
                );
            }
        }
    }

    /// Tenant isolation: every query that names a telemetry table must filter by organization
    /// (`OrgId = {oc_org:String}` or `org_id = ?`). Queries on a table chosen at run time get their
    /// WHERE clause from a helper that adds the org (e.g. `logs::scope`).
    #[test]
    fn telemetry_queries_filter_by_org() {
        let sources = [
            ("apm.rs", include_str!("apm.rs")),
            ("apm_pods.rs", include_str!("apm_pods.rs")),
            ("archives.rs", include_str!("archives.rs")),
            ("catalog.rs", include_str!("catalog.rs")),
            ("changes.rs", include_str!("changes.rs")),
            ("cloud_map.rs", include_str!("cloud_map.rs")),
            ("ci.rs", include_str!("ci.rs")),
            ("gitlab_ci.rs", include_str!("gitlab_ci.rs")),
            ("deployment_gates.rs", include_str!("deployment_gates.rs")),
            ("pr_gates.rs", include_str!("pr_gates.rs")),
            ("dashboards.rs", include_str!("dashboards.rs")),
            ("dashboard_reports.rs", include_str!("dashboard_reports.rs")),
            ("sheets.rs", include_str!("sheets.rs")),
            ("error_tracking.rs", include_str!("error_tracking.rs")),
            ("hosts.rs", include_str!("hosts.rs")),
            ("gpu.rs", include_str!("gpu.rs")),
            ("serverless.rs", include_str!("serverless.rs")),
            ("sql_editor.rs", include_str!("sql_editor.rs")),
            ("databases.rs", include_str!("databases.rs")),
            ("data_jobs.rs", include_str!("data_jobs.rs")),
            ("data_streams.rs", include_str!("data_streams.rs")),
            ("kafka_console.rs", include_str!("kafka_console.rs")),
            ("metric_inventory.rs", include_str!("metric_inventory.rs")),
            ("metric_rules.rs", include_str!("metric_rules.rs")),
            ("service_checks.rs", include_str!("service_checks.rs")),
            ("watchdog.rs", include_str!("watchdog.rs")),
            ("events.rs", include_str!("events.rs")),
            ("feature_flags.rs", include_str!("feature_flags.rs")),
            ("fleet.rs", include_str!("fleet.rs")),
            ("network.rs", include_str!("network.rs")),
            ("profiles.rs", include_str!("profiles.rs")),
            ("reference_tables.rs", include_str!("reference_tables.rs")),
            ("status_pages.rs", include_str!("status_pages.rs")),
            ("synthetics.rs", include_str!("synthetics.rs")),
            ("synthetics_exec.rs", include_str!("synthetics_exec.rs")),
            ("synthetics_net.rs", include_str!("synthetics_net.rs")),
            ("synthetics_suites.rs", include_str!("synthetics_suites.rs")),
            ("synthetics_browser.rs", include_str!("synthetics_browser.rs")),
            ("ai_testing.rs", include_str!("ai_testing.rs")),
            ("rum_analytics.rs", include_str!("rum_analytics.rs")),
            ("rum_replay.rs", include_str!("rum_replay.rs")),
            ("cloud_security.rs", include_str!("cloud_security.rs")),
            ("appsec.rs", include_str!("appsec.rs")),
            ("log_migration.rs", include_str!("log_migration.rs")),
            ("personal.rs", include_str!("personal.rs")),
            ("ai_guard.rs", include_str!("ai_guard.rs")),
            ("ai_guard_engine.rs", include_str!("ai_guard_engine.rs")),
            ("datadog_api/ai_guard.rs", include_str!("datadog_api/ai_guard.rs")),
            ("workload_protection.rs", include_str!("workload_protection.rs")),
            ("workload_catalog.rs", include_str!("workload_catalog.rs")),
            ("datadog_api/csm_threats.rs", include_str!("datadog_api/csm_threats.rs")),
            ("apm_monitors.rs", include_str!("apm_monitors.rs")),
            ("apm_settings.rs", include_str!("apm_settings.rs")),
            ("datadog_api/apm_config.rs", include_str!("datadog_api/apm_config.rs")),
            ("cloud_security_rules.rs", include_str!("cloud_security_rules.rs")),
            ("security_catalog.rs", include_str!("security_catalog.rs")),
            ("security_engine.rs", include_str!("security_engine.rs")),
            ("security_feed.rs", include_str!("security_feed.rs")),
            ("security_overview.rs", include_str!("security_overview.rs")),
            ("security_rules.rs", include_str!("security_rules.rs")),
            ("security_siem.rs", include_str!("security_siem.rs")),
            ("security_signals.rs", include_str!("security_signals.rs")),
            ("security_suppressions.rs", include_str!("security_suppressions.rs")),
            ("rum.rs", include_str!("rum.rs")),
            ("synthetics_explorer.rs", include_str!("synthetics_explorer.rs")),
            ("synthetics_settings.rs", include_str!("synthetics_settings.rs")),
            ("scorecards.rs", include_str!("scorecards.rs")),
            ("portal_home.rs", include_str!("portal_home.rs")),
            ("portal_sources.rs", include_str!("portal_sources.rs")),
            ("portal_catalog.rs", include_str!("portal_catalog.rs")),
            ("portal_reports.rs", include_str!("portal_reports.rs")),
            ("kubernetes.rs", include_str!("kubernetes.rs")),
            ("live.rs", include_str!("live.rs")),
            ("llm.rs", include_str!("llm.rs")),
            ("llm_attrs.rs", include_str!("llm_attrs.rs")),
            ("log_indexes.rs", include_str!("log_indexes.rs")),
            ("datadog_api/logs/indexes.rs", include_str!("datadog_api/logs/indexes.rs")),
            ("logs_config.rs", include_str!("logs_config.rs")),
            ("../log_forwarding.rs", include_str!("../log_forwarding.rs")),
            ("log_pipelines.rs", include_str!("log_pipelines.rs")),
            ("log_metrics.rs", include_str!("log_metrics.rs")),
            ("log_aggregates.rs", include_str!("log_aggregates.rs")),
            ("logs.rs", include_str!("logs.rs")),
            ("log_analytics.rs", include_str!("log_analytics.rs")),
            ("metrics.rs", include_str!("metrics.rs")),
            ("metrics/dashboard.rs", include_str!("metrics/dashboard.rs")),
            ("monitor_engine.rs", include_str!("monitor_engine.rs")),
            ("monitors.rs", include_str!("monitors.rs")),
            ("slos.rs", include_str!("slos.rs")),
            ("spans.rs", include_str!("spans.rs")),
            ("../logproc.rs", include_str!("../logproc.rs")),
            ("../log_quota.rs", include_str!("../log_quota.rs")),
            ("../live_feed.rs", include_str!("../live_feed.rs")),
            ("../log_ingest.rs", include_str!("../log_ingest.rs")),
            ("../log_normalize.rs", include_str!("../log_normalize.rs")),
            ("../log_records.rs", include_str!("../log_records.rs")),
            ("../metric_rollups.rs", include_str!("../metric_rollups.rs")),
            ("../self_monitoring.rs", include_str!("../self_monitoring.rs")),
        ];
        let mut missing = Vec::new();
        for (file, src) in sources {
            // Every string literal (queries span lines with `\` continuations).
            let mut rest = src;
            while let Some(start) = rest.find('"') {
                let body = &rest[start + 1..];
                let mut end = 0;
                let bytes = body.as_bytes();
                while end < bytes.len() && bytes[end] != b'"' {
                    end += if bytes[end] == b'\\' { 2 } else { 1 };
                }
                let lit = &body[..end.min(body.len())];
                let names_table = ["FROM otel.", "FROM oc.logs", "JOIN otel.", "JOIN oc.logs", "FROM oc.error_groups", "FROM oc.log_facets"]
                    .iter()
                    .any(|t| lit.contains(t));
                if names_table && !lit.contains("OrgId") && !lit.contains("org_id") {
                    missing.push(format!(
                        "{file}: {}",
                        lit.split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .chars()
                            .take(120)
                            .collect::<String>()
                    ));
                }
                rest = &body[(end + 1).min(body.len())..];
            }
        }
        assert!(
            missing.is_empty(),
            "queries without an org filter:\n{}",
            missing.join("\n")
        );
    }

    /// Read queries behind the UI go through `AppState::ch(org)`, which bounds their time and
    /// memory and counts them against the org's quota; the bare client has no limits.
    #[test]
    fn ui_queries_use_the_bounded_client() {
        let sources = [("logs.rs", include_str!("logs.rs"))];
        let unbounded: Vec<String> = sources
            .iter()
            .flat_map(|(file, src)| {
                src.lines()
                    .enumerate()
                    .filter(|(_, l)| l.contains("st.clickhouse."))
                    .map(move |(i, l)| format!("{file}:{}: {}", i + 1, l.trim()))
            })
            .collect();
        assert!(
            unbounded.is_empty(),
            "queries on the unbounded ClickHouse client (use st.ch(&org)):\n{}",
            unbounded.join("\n")
        );
    }

    /// Every source file of the server, relative to `src/routes`.
    fn server_sources() -> Vec<(&'static str, &'static str)> {
        vec![
            ("authentik_integration.rs", include_str!("authentik_integration.rs")),
            ("vanta_integration.rs", include_str!("vanta_integration.rs")),
            ("../vanta/mod.rs", include_str!("../vanta/mod.rs")),
            ("../vanta/api.rs", include_str!("../vanta/api.rs")),
            ("../vanta/sync.rs", include_str!("../vanta/sync.rs")),
            ("../vanta/users.rs", include_str!("../vanta/users.rs")),
            ("../vanta/custom.rs", include_str!("../vanta/custom.rs")),
            ("../vanta/findings.rs", include_str!("../vanta/findings.rs")),
            ("../vanta/scope.rs", include_str!("../vanta/scope.rs")),
            ("../vanta/vulnerabilities.rs", include_str!("../vanta/vulnerabilities.rs")),
            ("connectors.rs", include_str!("connectors.rs")),
            ("connector_oauth.rs", include_str!("connector_oauth.rs")),
            ("fleetdm_integration.rs", include_str!("fleetdm_integration.rs")),
            ("gitlab_audit_integration.rs", include_str!("gitlab_audit_integration.rs")),
            ("google_workspace_integration.rs", include_str!("google_workspace_integration.rs")),
            ("aws_integration.rs", include_str!("aws_integration.rs")),
            ("azure_integration.rs", include_str!("azure_integration.rs")),
            ("entra_logs.rs", include_str!("entra_logs.rs")),
            ("gcp_integration.rs", include_str!("gcp_integration.rs")),
            ("kubernetes_autoscaling.rs", include_str!("kubernetes_autoscaling.rs")),
            ("kubernetes_integration.rs", include_str!("kubernetes_integration.rs")),
            ("kubernetes_recommender.rs", include_str!("kubernetes_recommender.rs")),
            ("kubernetes_remediation.rs", include_str!("kubernetes_remediation.rs")),
            ("kubernetes_rollouts.rs", include_str!("kubernetes_rollouts.rs")),
            ("../aws/mod.rs", include_str!("../aws/mod.rs")),
            ("../aws/api.rs", include_str!("../aws/api.rs")),
            ("../aws/crawler.rs", include_str!("../aws/crawler.rs")),
            ("../cloud/mod.rs", include_str!("../cloud/mod.rs")),
            ("../cloud/jobs.rs", include_str!("../cloud/jobs.rs")),
            ("../cloud/kafka.rs", include_str!("../cloud/kafka.rs")),
            ("../cloud/naming.rs", include_str!("../cloud/naming.rs")),
            ("../cloud/resources.rs", include_str!("../cloud/resources.rs")),
            ("../cloud/testing.rs", include_str!("../cloud/testing.rs")),
            ("../authentik/mod.rs", include_str!("../authentik/mod.rs")),
            ("../authentik/api.rs", include_str!("../authentik/api.rs")),
            ("../authentik/crawler.rs", include_str!("../authentik/crawler.rs")),
            ("../authentik/fixtures.rs", include_str!("../authentik/fixtures.rs")),
            ("../authentik/logs.rs", include_str!("../authentik/logs.rs")),
            ("../entra/mod.rs", include_str!("../entra/mod.rs")),
            ("../entra/api.rs", include_str!("../entra/api.rs")),
            ("../entra/crawler.rs", include_str!("../entra/crawler.rs")),
            ("../entra/fixtures.rs", include_str!("../entra/fixtures.rs")),
            ("../entra/logs.rs", include_str!("../entra/logs.rs")),
            ("../connectors/mod.rs", include_str!("../connectors/mod.rs")),
            ("../connectors/assets.rs", include_str!("../connectors/assets.rs")),
            ("../connectors/push.rs", include_str!("../connectors/push.rs")),
            ("../connectors/native.rs", include_str!("../connectors/native.rs")),
            ("../connectors/net.rs", include_str!("../connectors/net.rs")),
            ("../connectors/runner.rs", include_str!("../connectors/runner.rs")),
            ("../connectors/store.rs", include_str!("../connectors/store.rs")),
            ("../connectors/sources/mod.rs", include_str!("../connectors/sources/mod.rs")),
            ("../connectors/sources/crowdstrike_fdr.rs", include_str!("../connectors/sources/crowdstrike_fdr.rs")),
            ("../connectors/sources/proofpoint_pod.rs", include_str!("../connectors/sources/proofpoint_pod.rs")),
            ("../email/mod.rs", include_str!("../email/mod.rs")),
            ("../email/chart.rs", include_str!("../email/chart.rs")),
            ("../email/frame.rs", include_str!("../email/frame.rs")),
            ("../email/logo.rs", include_str!("../email/logo.rs")),
            ("../email/preview.rs", include_str!("../email/preview.rs")),
            ("../email/signed_link.rs", include_str!("../email/signed_link.rs")),
            ("../email/templates.rs", include_str!("../email/templates.rs")),
            ("../sds/mod.rs", include_str!("../sds/mod.rs")),
            ("../sds/patterns.rs", include_str!("../sds/patterns.rs")),
            ("../sds/config.rs", include_str!("../sds/config.rs")),
            ("../fleetdm/mod.rs", include_str!("../fleetdm/mod.rs")),
            ("../fleetdm/api.rs", include_str!("../fleetdm/api.rs")),
            ("../fleetdm/crawler.rs", include_str!("../fleetdm/crawler.rs")),
            ("../fleetdm/fixtures.rs", include_str!("../fleetdm/fixtures.rs")),
            ("../fleetdm/hosts.rs", include_str!("../fleetdm/hosts.rs")),
            ("../fleetdm/logs.rs", include_str!("../fleetdm/logs.rs")),
            ("../gitlab/mod.rs", include_str!("../gitlab/mod.rs")),
            ("../gitlab/api.rs", include_str!("../gitlab/api.rs")),
            ("../gitlab/crawler.rs", include_str!("../gitlab/crawler.rs")),
            ("../gitlab/fixtures.rs", include_str!("../gitlab/fixtures.rs")),
            ("../gitlab/lockfiles.rs", include_str!("../gitlab/lockfiles.rs")),
            ("../gitlab/otlp.rs", include_str!("../gitlab/otlp.rs")),
            ("../gitlab/security.rs", include_str!("../gitlab/security.rs")),
            ("../gitlab_audit/mod.rs", include_str!("../gitlab_audit/mod.rs")),
            ("../gitlab_audit/api.rs", include_str!("../gitlab_audit/api.rs")),
            ("../gitlab_audit/crawler.rs", include_str!("../gitlab_audit/crawler.rs")),
            ("../gitlab_audit/fixtures.rs", include_str!("../gitlab_audit/fixtures.rs")),
            ("../gitlab_audit/logs.rs", include_str!("../gitlab_audit/logs.rs")),
            ("../google_workspace/mod.rs", include_str!("../google_workspace/mod.rs")),
            ("../google_workspace/api.rs", include_str!("../google_workspace/api.rs")),
            ("../google_workspace/crawler.rs", include_str!("../google_workspace/crawler.rs")),
            ("../google_workspace/fixtures.rs", include_str!("../google_workspace/fixtures.rs")),
            ("../google_workspace/logs.rs", include_str!("../google_workspace/logs.rs")),
            ("../azure/mod.rs", include_str!("../azure/mod.rs")),
            ("../azure/api.rs", include_str!("../azure/api.rs")),
            ("../azure/crawler.rs", include_str!("../azure/crawler.rs")),
            ("../bills/mod.rs", include_str!("../bills/mod.rs")),
            ("../bills/aws.rs", include_str!("../bills/aws.rs")),
            ("../bills/azure.rs", include_str!("../bills/azure.rs")),
            ("../bills/enrich.rs", include_str!("../bills/enrich.rs")),
            ("../bills/import.rs", include_str!("../bills/import.rs")),
            ("../azure/naming.rs", include_str!("../azure/naming.rs")),
            ("../gcp/mod.rs", include_str!("../gcp/mod.rs")),
            ("../gcp/api.rs", include_str!("../gcp/api.rs")),
            ("../gcp/crawler.rs", include_str!("../gcp/crawler.rs")),
            ("../gcp/naming.rs", include_str!("../gcp/naming.rs")),
            ("../aws/naming.rs", include_str!("../aws/naming.rs")),
            ("cloud_cost.rs", include_str!("cloud_cost.rs")),
            ("cloud_cost_bills.rs", include_str!("cloud_cost_bills.rs")),
            ("cloud_cost_recommendations.rs", include_str!("cloud_cost_recommendations.rs")),
            ("code_security.rs", include_str!("code_security.rs")),
            ("code_security_model.rs", include_str!("code_security_model.rs")),
            ("remediation.rs", include_str!("remediation.rs")),
            ("remediation_model.rs", include_str!("remediation_model.rs")),
            ("remediation_infra.rs", include_str!("remediation_infra.rs")),
            ("remediation_manifests.rs", include_str!("remediation_manifests.rs")),
            ("datadog_api/cost.rs", include_str!("datadog_api/cost.rs")),
            ("datadog_api/cost_bills.rs", include_str!("datadog_api/cost_bills.rs")),
            ("metric_catalog.rs", include_str!("metric_catalog.rs")),
            ("resource_changes.rs", include_str!("resource_changes.rs")),
            ("apm.rs", include_str!("apm.rs")),
            ("apm_pods.rs", include_str!("apm_pods.rs")),
            ("archives.rs", include_str!("archives.rs")),
            ("auth.rs", include_str!("auth.rs")),
            ("catalog.rs", include_str!("catalog.rs")),
            ("changes.rs", include_str!("changes.rs")),
            ("cloud_map.rs", include_str!("cloud_map.rs")),
            ("ci.rs", include_str!("ci.rs")),
            ("gitlab_ci.rs", include_str!("gitlab_ci.rs")),
            ("slack.rs", include_str!("slack.rs")),
            ("slack_app.rs", include_str!("slack_app.rs")),
            ("datadog_api/slack_integration.rs", include_str!("datadog_api/slack_integration.rs")),
            ("deployment_gates.rs", include_str!("deployment_gates.rs")),
            ("pr_gates.rs", include_str!("pr_gates.rs")),
            ("dashboards.rs", include_str!("dashboards.rs")),
            ("dashboard_reports.rs", include_str!("dashboard_reports.rs")),
            ("sheets.rs", include_str!("sheets.rs")),
            ("downtimes.rs", include_str!("downtimes.rs")),
            ("error_tracking.rs", include_str!("error_tracking.rs")),
            ("events.rs", include_str!("events.rs")),
            ("event_correlation.rs", include_str!("event_correlation.rs")),
            ("event_settings.rs", include_str!("event_settings.rs")),
            ("derived_metrics.rs", include_str!("derived_metrics.rs")),
            ("feature_flags.rs", include_str!("feature_flags.rs")),
            ("fleet.rs", include_str!("fleet.rs")),
            ("health.rs", include_str!("health.rs")),
            ("hosts.rs", include_str!("hosts.rs")),
            ("gpu.rs", include_str!("gpu.rs")),
            ("serverless.rs", include_str!("serverless.rs")),
            ("sql_editor.rs", include_str!("sql_editor.rs")),
            ("databases.rs", include_str!("databases.rs")),
            ("datadog_api/mod.rs", include_str!("datadog_api/mod.rs")),
            ("datadog_api/validate.rs", include_str!("datadog_api/validate.rs")),
            ("datadog_api/current_user.rs", include_str!("datadog_api/current_user.rs")),
            ("datadog_api/dashboards.rs", include_str!("datadog_api/dashboards.rs")),
            ("datadog_api/dashboard_lists.rs", include_str!("datadog_api/dashboard_lists.rs")),
            ("datadog_api/dashboard_widgets.rs", include_str!("datadog_api/dashboard_widgets.rs")),
            ("datadog_api/monitors.rs", include_str!("datadog_api/monitors.rs")),
            ("datadog_api/downtimes.rs", include_str!("datadog_api/downtimes.rs")),
            ("datadog_api/users.rs", include_str!("datadog_api/users.rs")),
            ("datadog_api/roles.rs", include_str!("datadog_api/roles.rs")),
            ("datadog_api/rum.rs", include_str!("datadog_api/rum.rs")),
            ("datadog_api/logs/mod.rs", include_str!("datadog_api/logs/mod.rs")),
            ("datadog_api/logs/indexes.rs", include_str!("datadog_api/logs/indexes.rs")),
            ("datadog_api/logs/archives.rs", include_str!("datadog_api/logs/archives.rs")),
            ("datadog_api/logs/pipelines.rs", include_str!("datadog_api/logs/pipelines.rs")),
            ("datadog_api/logs/metrics.rs", include_str!("datadog_api/logs/metrics.rs")),
            ("datadog_api/logs/restrictions.rs", include_str!("datadog_api/logs/restrictions.rs")),
            ("datadog_api/logs/destinations.rs", include_str!("datadog_api/logs/destinations.rs")),
            ("logs_config.rs", include_str!("logs_config.rs")),
            ("../log_forwarding.rs", include_str!("../log_forwarding.rs")),
            ("datadog_api/teams.rs", include_str!("datadog_api/teams.rs")),
            ("datadog_api/keys.rs", include_str!("datadog_api/keys.rs")),
            ("datadog_api/permissions.rs", include_str!("datadog_api/permissions.rs")),
            ("datadog_api/replay.rs", include_str!("datadog_api/replay.rs")),
            ("datadog_api/slos.rs", include_str!("datadog_api/slos.rs")),
            ("datadog_api/slo_corrections.rs", include_str!("datadog_api/slo_corrections.rs")),
            ("data_jobs.rs", include_str!("data_jobs.rs")),
            ("data_streams.rs", include_str!("data_streams.rs")),
            ("kafka_console.rs", include_str!("kafka_console.rs")),
            ("metric_inventory.rs", include_str!("metric_inventory.rs")),
            ("metric_rules.rs", include_str!("metric_rules.rs")),
            ("service_checks.rs", include_str!("service_checks.rs")),
            ("watchdog.rs", include_str!("watchdog.rs")),
            ("identity.rs", include_str!("identity.rs")),
            ("incident_views.rs", include_str!("incident_views.rs")),
            ("incidents.rs", include_str!("incidents.rs")),
            ("integration_dashboards.rs", include_str!("integration_dashboards.rs")),
            ("integration_installs.rs", include_str!("integration_installs.rs")),
            ("ingest_keys.rs", include_str!("ingest_keys.rs")),
            ("instance.rs", include_str!("instance.rs")),
            ("kubernetes.rs", include_str!("kubernetes.rs")),
            ("live.rs", include_str!("live.rs")),
            ("llm.rs", include_str!("llm.rs")),
            ("llm_attrs.rs", include_str!("llm_attrs.rs")),
            ("llm_checks.rs", include_str!("llm_checks.rs")),
            ("log_indexes.rs", include_str!("log_indexes.rs")),
            ("log_metrics.rs", include_str!("log_metrics.rs")),
            ("log_aggregates.rs", include_str!("log_aggregates.rs")),
            ("log_pipelines.rs", include_str!("log_pipelines.rs")),
            ("log_restrictions.rs", include_str!("log_restrictions.rs")),
            ("sensitive_data_scanner.rs", include_str!("sensitive_data_scanner.rs")),
            ("datadog_api/sensitive_data_scanner.rs", include_str!("datadog_api/sensitive_data_scanner.rs")),
            ("logs.rs", include_str!("logs.rs")),
            ("log_analytics.rs", include_str!("log_analytics.rs")),
            ("metrics.rs", include_str!("metrics.rs")),
            ("metrics/dashboard.rs", include_str!("metrics/dashboard.rs")),
            ("mod.rs", include_str!("mod.rs")),
            ("monitor_engine.rs", include_str!("monitor_engine.rs")),
            ("monitor_formula.rs", include_str!("monitor_formula.rs")),
            ("monitors.rs", include_str!("monitors.rs")),
            ("network.rs", include_str!("network.rs")),
            ("assist.rs", include_str!("assist.rs")),
            ("assist_provider.rs", include_str!("assist_provider.rs")),
            ("assist_runs.rs", include_str!("assist_runs.rs")),
            ("assist_agents.rs", include_str!("assist_agents.rs")),
            ("assist_usage.rs", include_str!("assist_usage.rs")),
            ("assist_code.rs", include_str!("assist_code.rs")),
            ("../assist/code.rs", include_str!("../assist/code.rs")),
            ("../assist/runs.rs", include_str!("../assist/runs.rs")),
            ("../assist/mod.rs", include_str!("../assist/mod.rs")),
            ("../browser/mod.rs", include_str!("../browser/mod.rs")),
            ("../browser/client.rs", include_str!("../browser/client.rs")),
            ("../browser/steps.rs", include_str!("../browser/steps.rs")),
            ("../assist/agent.rs", include_str!("../assist/agent.rs")),
            ("../assist/http.rs", include_str!("../assist/http.rs")),
            ("../assist/llm.rs", include_str!("../assist/llm.rs")),
            ("../assist/prompt.rs", include_str!("../assist/prompt.rs")),
            ("../assist/tools.rs", include_str!("../assist/tools.rs")),
            ("../assist/testing.rs", include_str!("../assist/testing.rs")),
            ("mcp.rs", include_str!("mcp.rs")),
            ("../mcp/mod.rs", include_str!("../mcp/mod.rs")),
            ("../mcp/tools.rs", include_str!("../mcp/tools.rs")),
            ("notebooks.rs", include_str!("notebooks.rs")),
            ("notifications.rs", include_str!("notifications.rs")),
            ("on_call.rs", include_str!("on_call.rs")),
            ("on_call_escalation.rs", include_str!("on_call_escalation.rs")),
            ("on_call_links.rs", include_str!("on_call_links.rs")),
            ("on_call_schedule.rs", include_str!("on_call_schedule.rs")),
            ("portal_action_steps.rs", include_str!("portal_action_steps.rs")),
            ("portal_actions.rs", include_str!("portal_actions.rs")),
            ("portal_surveys.rs", include_str!("portal_surveys.rs")),
            ("portal_catalog.rs", include_str!("portal_catalog.rs")),
            ("portal_model.rs", include_str!("portal_model.rs")),
            ("portal_reports.rs", include_str!("portal_reports.rs")),
            ("workflow_cron.rs", include_str!("workflow_cron.rs")),
            ("workflow_engine.rs", include_str!("workflow_engine.rs")),
            ("workflow_expr.rs", include_str!("workflow_expr.rs")),
            ("workflows.rs", include_str!("workflows.rs")),
            ("apps.rs", include_str!("apps.rs")),
            ("profiles.rs", include_str!("profiles.rs")),
            ("reference_tables.rs", include_str!("reference_tables.rs")),
            ("resource_policies.rs", include_str!("resource_policies.rs")),
            ("resource_policy_rules.rs", include_str!("resource_policy_rules.rs")),
            ("provenance.rs", include_str!("provenance.rs")),
            ("tagging_policies.rs", include_str!("tagging_policies.rs")),
            ("tagging_rules.rs", include_str!("tagging_rules.rs")),
            ("scorecard_rules.rs", include_str!("scorecard_rules.rs")),
            ("scorecards.rs", include_str!("scorecards.rs")),
            ("portal_home.rs", include_str!("portal_home.rs")),
            ("portal_sources.rs", include_str!("portal_sources.rs")),
            ("slo_math.rs", include_str!("slo_math.rs")),
            ("slos.rs", include_str!("slos.rs")),
            ("status_pages.rs", include_str!("status_pages.rs")),
            ("synthetics.rs", include_str!("synthetics.rs")),
            ("synthetics_exec.rs", include_str!("synthetics_exec.rs")),
            ("synthetics_net.rs", include_str!("synthetics_net.rs")),
            ("rum_analytics.rs", include_str!("rum_analytics.rs")),
            ("rum_replay.rs", include_str!("rum_replay.rs")),
            ("cloud_security.rs", include_str!("cloud_security.rs")),
            ("cloud_security_explore.rs", include_str!("cloud_security_explore.rs")),
            ("../spa.rs", include_str!("../spa.rs")),
            ("appsec.rs", include_str!("appsec.rs")),
            ("log_migration.rs", include_str!("log_migration.rs")),
            ("personal.rs", include_str!("personal.rs")),
            ("ai_guard.rs", include_str!("ai_guard.rs")),
            ("ai_guard_engine.rs", include_str!("ai_guard_engine.rs")),
            ("datadog_api/ai_guard.rs", include_str!("datadog_api/ai_guard.rs")),
            ("workload_protection.rs", include_str!("workload_protection.rs")),
            ("workload_catalog.rs", include_str!("workload_catalog.rs")),
            ("datadog_api/csm_threats.rs", include_str!("datadog_api/csm_threats.rs")),
            ("apm_monitors.rs", include_str!("apm_monitors.rs")),
            ("apm_settings.rs", include_str!("apm_settings.rs")),
            ("datadog_api/azure_integration.rs", include_str!("datadog_api/azure_integration.rs")),
            ("datadog_api/gcp_integration.rs", include_str!("datadog_api/gcp_integration.rs")),
            ("datadog_api/apm_config.rs", include_str!("datadog_api/apm_config.rs")),
            ("datadog_api/aws_integration.rs", include_str!("datadog_api/aws_integration.rs")),
            ("cloud_security_rules.rs", include_str!("cloud_security_rules.rs")),
            ("security_catalog.rs", include_str!("security_catalog.rs")),
            ("security_engine.rs", include_str!("security_engine.rs")),
            ("security_feed.rs", include_str!("security_feed.rs")),
            ("security_overview.rs", include_str!("security_overview.rs")),
            ("security_rules.rs", include_str!("security_rules.rs")),
            ("security_siem.rs", include_str!("security_siem.rs")),
            ("security_signals.rs", include_str!("security_signals.rs")),
            ("security_suppressions.rs", include_str!("security_suppressions.rs")),
            ("datadog_api/security_monitoring.rs", include_str!("datadog_api/security_monitoring.rs")),
            ("datadog_api/appsec.rs", include_str!("datadog_api/appsec.rs")),
            ("rum.rs", include_str!("rum.rs")),
            ("synthetics_suites.rs", include_str!("synthetics_suites.rs")),
            ("synthetics_browser.rs", include_str!("synthetics_browser.rs")),
            ("ai_testing.rs", include_str!("ai_testing.rs")),
            ("synthetics_explorer.rs", include_str!("synthetics_explorer.rs")),
            ("synthetics_settings.rs", include_str!("synthetics_settings.rs")),
            ("spans.rs", include_str!("spans.rs")),
            ("sso.rs", include_str!("sso.rs")),
            ("standard_attributes.rs", include_str!("standard_attributes.rs")),
            ("../auth/crypto.rs", include_str!("../auth/crypto.rs")),
            ("../auth/mod.rs", include_str!("../auth/mod.rs")),
            ("../auth/password.rs", include_str!("../auth/password.rs")),
            ("../auth/totp.rs", include_str!("../auth/totp.rs")),
            ("../config.rs", include_str!("../config.rs")),
            ("../spl.rs", include_str!("../spl.rs")),
            ("../cache.rs", include_str!("../cache.rs")),
            ("../demo.rs", include_str!("../demo.rs")),
            ("../error.rs", include_str!("../error.rs")),
            ("../log_access.rs", include_str!("../log_access.rs")),
            ("../log_metrics.rs", include_str!("../log_metrics.rs")),
            ("../log_metric_outbox.rs", include_str!("../log_metric_outbox.rs")),
            ("../ingest_stats.rs", include_str!("../ingest_stats.rs")),
            ("../log_quota.rs", include_str!("../log_quota.rs")),
            ("../logproc.rs", include_str!("../logproc.rs")),
            ("../live_feed.rs", include_str!("../live_feed.rs")),
            ("../log_ingest.rs", include_str!("../log_ingest.rs")),
            ("../log_normalize.rs", include_str!("../log_normalize.rs")),
            ("../log_records.rs", include_str!("../log_records.rs")),
            ("../posture/mod.rs", include_str!("../posture/mod.rs")),
            ("../posture/ocsf.rs", include_str!("../posture/ocsf.rs")),
            ("../posture/datadog.rs", include_str!("../posture/datadog.rs")),
            ("../posture/store.rs", include_str!("../posture/store.rs")),
            ("cloud_posture.rs", include_str!("cloud_posture.rs")),
            ("datadog_api/security_findings.rs", include_str!("datadog_api/security_findings.rs")),
            ("../log_stack.rs", include_str!("../log_stack.rs")),
            ("../main.rs", include_str!("../main.rs")),
            ("../metric_rollups.rs", include_str!("../metric_rollups.rs")),
            ("../self_monitoring.rs", include_str!("../self_monitoring.rs")),
            ("../org_limits.rs", include_str!("../org_limits.rs")),
            ("../pipelines/dates.rs", include_str!("../pipelines/dates.rs")),
            ("../pipelines/filter.rs", include_str!("../pipelines/filter.rs")),
            ("../pipelines/grok.rs", include_str!("../pipelines/grok.rs")),
            ("../pipelines/rubyhash.rs", include_str!("../pipelines/rubyhash.rs")),
            ("../pipelines/samples.rs", include_str!("../pipelines/samples.rs")),
            ("../pipelines/useragent.rs", include_str!("../pipelines/useragent.rs")),
            ("../pipelines/xml.rs", include_str!("../pipelines/xml.rs")),
            ("../pipelines/library.rs", include_str!("../pipelines/library.rs")),
            ("../pipelines/log.rs", include_str!("../pipelines/log.rs")),
            ("../pipelines/mod.rs", include_str!("../pipelines/mod.rs")),
            ("../pipelines/processors.rs", include_str!("../pipelines/processors.rs")),
            ("../s3.rs", include_str!("../s3.rs")),
            ("../standard_attributes.rs", include_str!("../standard_attributes.rs")),
            ("../state.rs", include_str!("../state.rs")),
            ("../ttl_cache.rs", include_str!("../ttl_cache.rs")),
            ("../test_support.rs", include_str!("../test_support.rs")),
        ]
    }

    /// The code of a source file without its tests.
    fn without_tests(src: &str) -> &str {
        src.split("#[cfg(test)]").next().unwrap_or(src)
    }

    /// The string literals of a source file (queries span lines with `\` continuations).
    fn string_literals(src: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = src;
        while let Some(start) = rest.find('"') {
            let body = &rest[start + 1..];
            let bytes = body.as_bytes();
            let mut end = 0;
            while end < bytes.len() && bytes[end] != b'"' {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            out.push(&body[..end.min(body.len())]);
            rest = &body[(end + 1).min(body.len())..];
        }
        out
    }

    /// `a/routes/../b.rs` → `a/b.rs`.
    fn normalize(p: &std::path::Path) -> std::path::PathBuf {
        let mut out = std::path::PathBuf::new();
        for c in p.components() {
            match c {
                std::path::Component::ParentDir => {
                    out.pop();
                }
                c => out.push(c),
            }
        }
        out
    }

    /// The source guards below see every file: a new one must be added to `server_sources`.
    #[test]
    fn source_guards_cover_every_file() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let listed: std::collections::HashSet<std::path::PathBuf> = server_sources()
            .iter()
            .map(|(f, _)| normalize(&root.join("routes").join(f)))
            .collect();
        let mut stack = vec![root];
        let mut missing = Vec::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && !listed.contains(&normalize(&path))
                {
                    missing.push(path.display().to_string());
                }
            }
        }
        assert!(
            missing.is_empty(),
            "add these files to server_sources():\n{}",
            missing.join("\n")
        );
    }

    /// Log data access: a query that names a log table itself skips the reader's restriction
    /// queries, which `logs::scope` adds. Only the reads below may do that, and none of them serves
    /// log events to a user; every other read builds its table and WHERE clause with
    /// `logs::scope`, which always carries the restriction.
    #[test]
    fn log_reads_go_through_the_restricted_scope() {
        const ALLOWED: &[(&str, &str, &str)] = &[
            (
                "log_indexes.rs",
                "FROM logs_read WHERE org_id = ? AND timestamp >= now() - INTERVAL 25 HOUR GROUP BY index_name, hour",
                "per-index volumes on the index settings (counts)",
            ),
            (
                "datadog_api/logs/indexes.rs",
                "SELECT count() FROM logs WHERE org_id = ? AND index_name = ?",
                "whether an index reached its daily quota (a count)",
            ),
            (
                "archives.rs",
                "FROM logs_raw_read WHERE {clause}",
                "every log of a clause (`every_log`): the archiver (background) and today's ingested volume (a count)",
            ),
            (
                "instance.rs",
                "count() AS n FROM oc.logs_read WHERE timestamp > now() - INTERVAL 1 DAY GROUP BY org_id",
                "per-org volumes for instance admins (counts)",
            ),
            (
                "../log_quota.rs",
                "SELECT count() FROM logs_read WHERE org_id = ? AND index_name = ?",
                "one-time per-org/index cutover quota baseline (count only)",
            ),
            (
                "../log_ingest.rs",
                "max(UUIDv7ToDateTime(id))) FROM logs_raw_dedup WHERE timestamp",
                "where the earlier log path stopped, once at startup (internal ingestion, a single id)",
            ),
            (
                "../logproc.rs",
                "retention_days FROM logs_read WHERE org_id = ?",
                "the indexer's persisted quota admissions (internal ingestion, scoped to the org)",
            ),
        ];
        let mut direct = Vec::new();
        for (file, src) in server_sources() {
            for lit in string_literals(without_tests(src)) {
                let names_log_table = ["FROM logs", "FROM oc.logs", "JOIN logs", "JOIN oc.logs"]
                    .iter()
                    .any(|t| lit.contains(t));
                let allowed = ALLOWED
                    .iter()
                    .any(|(f, fragment, _)| *f == file && lit.contains(fragment));
                if names_log_table && !allowed {
                    let text = lit.split_whitespace().collect::<Vec<_>>().join(" ");
                    direct.push(format!("{file}: {}", text.chars().take(120).collect::<String>()));
                }
            }
        }
        assert!(
            direct.is_empty(),
            "log reads that skip the restriction queries (use logs::scope):\n{}",
            direct.join("\n")
        );
    }

    /// `LogAccess::org_background()` reads every log of the org: only the monitor engine's own
    /// evaluation (and backfill, the replay filling status pages' history, and the graph of its notification emails), the scorecards' per-service log counts and Cloud SIEM's detection
    /// engine may use it, never to serve log events.
    #[test]
    fn unrestricted_log_access_is_only_for_background_jobs() {
        const ALLOWED: &[(&str, usize)] = &[("monitors.rs", 4), ("scorecards.rs", 1), ("security_engine.rs", 1)];
        for (file, src) in server_sources() {
            if file == "../log_access.rs" {
                continue;
            }
            let uses = without_tests(src)
                .matches("LogAccess::org_background()")
                .count();
            let allowed = ALLOWED.iter().find(|(f, _)| *f == file).map_or(0, |(_, n)| *n);
            assert_eq!(
                uses, allowed,
                "{file} reads logs unrestricted (LogAccess::org_background()) {uses} times, {allowed} allowed"
            );
        }
    }
}
