import { lazy, Suspense, useState } from 'react';
import { Loading } from './components/ui/AsyncState';
import { Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { PageHeader } from './components/shell/PageHeader';
import { Sidebar, useNavMode } from './components/shell/Sidebar';
import { TimeProvider } from './components/shell/TimeContext';
import { TopBar } from './components/shell/TopBar';
import { LOGS_CONFIG_SLUGS, LogsConfigComingSoon, LogsConfigLayout } from './pages/logs/LogsConfigLayout';
import { useTheme } from './theme/mode';

// Pages load with their route: each area is its own chunk.
const IndexesPage = lazy(() => import('./pages/logs/IndexesPage').then((m) => ({ default: m.IndexesPage })));
const PipelinesPage = lazy(() => import('./pages/logs/PipelinesPage').then((m) => ({ default: m.PipelinesPage })));
const GenerateMetricsPage = lazy(() => import('./pages/logs/GenerateMetricsPage').then((m) => ({ default: m.GenerateMetricsPage })));
const StandardAttributesPage = lazy(() => import('./pages/logs/StandardAttributesPage').then((m) => ({ default: m.StandardAttributesPage })));
const DataAccessPage = lazy(() => import('./pages/logs/DataAccessPage').then((m) => ({ default: m.DataAccessPage })));
const DataRetentionPage = lazy(() => import('./pages/settings/DataRetentionPage').then((m) => ({ default: m.DataRetentionPage })));
const MonitorSettingsPage = lazy(() => import('./pages/monitors/MonitorSettingsPage').then((m) => ({ default: m.MonitorSettingsPage })));
const ArchiveSearchPage = lazy(() => import('./pages/logs/ArchiveSearchPage').then((m) => ({ default: m.ArchiveSearchPage })));
const ArchivesPage = lazy(() => import('./pages/logs/ArchivesPage').then((m) => ({ default: m.ArchivesPage })));
const RehydrationsPage = lazy(() => import('./pages/logs/RehydrationsPage').then((m) => ({ default: m.RehydrationsPage })));
const FlexLogsPage = lazy(() => import('./pages/logs/FlexLogsPage').then((m) => ({ default: m.FlexLogsPage })));
const MetricsLayout = lazy(() => import('./pages/metrics/MetricsLayout').then((m) => ({ default: m.MetricsLayout })));
const MetricsExplorer = lazy(() => import('./pages/metrics/MetricsExplorer').then((m) => ({ default: m.MetricsExplorer })));
const MetricsCatalog = lazy(() => import('./pages/metrics/MetricsCatalog').then((m) => ({ default: m.MetricsCatalog })));
const MetricsOverview = lazy(() => import('./pages/metrics/MetricsOverview').then((m) => ({ default: m.MetricsOverview })));
const DerivedMetrics = lazy(() => import('./pages/metrics/DerivedMetrics').then((m) => ({ default: m.DerivedMetrics })));
const FilteredMetricsPage = lazy(() => import('./pages/metrics/settings/MetricsSettings').then((m) => ({ default: m.FilteredMetricsPage })));
const MetricRulesPage = lazy(() => import('./pages/metrics/settings/MetricsSettings').then((m) => ({ default: m.MetricRulesPage })));
const MetricsSettingsLayout = lazy(() => import('./pages/metrics/settings/MetricsSettings').then((m) => ({ default: m.MetricsSettingsLayout })));
const CheckSummary = lazy(() => import('./pages/checks/CheckSummary').then((m) => ({ default: m.CheckSummary })));
const ExternalProviderStatus = lazy(() => import('./pages/watchdog/WatchdogLayout').then((m) => ({ default: m.ExternalProviderStatus })));
const WatchdogLayout = lazy(() => import('./pages/watchdog/WatchdogLayout').then((m) => ({ default: m.WatchdogLayout })));
const WatchdogPage = lazy(() => import('./pages/watchdog/WatchdogPage').then((m) => ({ default: m.WatchdogPage })));
const ReleaseNotesPage = lazy(() => import('./pages/releaseNotes/ReleaseNotesPage').then((m) => ({ default: m.ReleaseNotesPage })));
const SetupGuidePage = lazy(() => import('./pages/setup/SetupGuidePage').then((m) => ({ default: m.SetupGuidePage })));
const ReferenceTableCreatePage = lazy(() => import('./pages/integrations/ReferenceTableCreatePage').then((m) => ({ default: m.ReferenceTableCreatePage })));
const AwsPage = lazy(() => import('./pages/integrations/aws/AwsPage').then((m) => ({ default: m.AwsPage })));
const AddAwsAccountPage = lazy(() => import('./pages/integrations/aws/AddAwsAccountPage').then((m) => ({ default: m.AddAwsAccountPage })));
const KubernetesIntegrationPage = lazy(() => import('./pages/integrations/kubernetes/KubernetesIntegrationPage').then((m) => ({ default: m.KubernetesIntegrationPage })));
const SlackPage = lazy(() => import('./pages/integrations/slack/SlackPage').then((m) => ({ default: m.SlackPage })));
const AuthentikIntegrationPage = lazy(() => import('./pages/integrations/authentik/AuthentikIntegrationPage').then((m) => ({ default: m.AuthentikIntegrationPage })));
const ConnectorPage = lazy(() => import('./pages/integrations/connectors/ConnectorPage').then((m) => ({ default: m.ConnectorPage })));
const FleetdmIntegrationPage = lazy(() => import('./pages/integrations/fleetdm/FleetdmIntegrationPage').then((m) => ({ default: m.FleetdmIntegrationPage })));
const VantaIntegrationPage = lazy(() => import('./pages/integrations/vanta/VantaIntegrationPage').then((m) => ({ default: m.VantaIntegrationPage })));
const GitlabAuditIntegrationPage = lazy(() => import('./pages/integrations/gitlabAudit/GitlabAuditIntegrationPage').then((m) => ({ default: m.GitlabAuditIntegrationPage })));
const GoogleWorkspaceIntegrationPage = lazy(() => import('./pages/integrations/googleWorkspace/GoogleWorkspaceIntegrationPage').then((m) => ({ default: m.GoogleWorkspaceIntegrationPage })));
const AzurePage = lazy(() => import('./pages/integrations/azure/AzurePage').then((m) => ({ default: m.AzurePage })));
const AddAzurePage = lazy(() => import('./pages/integrations/azure/AddAzurePage').then((m) => ({ default: m.AddAzurePage })));
const GcpPage = lazy(() => import('./pages/integrations/gcp/GcpPage').then((m) => ({ default: m.GcpPage })));
const AddGcpPage = lazy(() => import('./pages/integrations/gcp/AddGcpPage').then((m) => ({ default: m.AddGcpPage })));
const ApiKeysPage = lazy(() => import('./pages/settings/ApiKeysPage').then((m) => ({ default: m.ApiKeysPage })));
const InstanceOrgsPage = lazy(() => import('./pages/instance/InstanceOrgsPage').then((m) => ({ default: m.InstanceOrgsPage })));
const ApmComingSoon = lazy(() => import('./pages/apm/ApmLayout').then((m) => ({ default: m.ApmComingSoon })));
const ApmLayout = lazy(() => import('./pages/apm/ApmLayout').then((m) => ({ default: m.ApmLayout })));
const ApmSettingsLayout = lazy(() => import('./pages/apm/settings/ApmSettingsLayout').then((m) => ({ default: m.ApmSettingsLayout })));
const ApmSettingsOverviewPage = lazy(() => import('./pages/apm/settings/OverviewPage').then((m) => ({ default: m.ApmSettingsOverviewPage })));
const ApmDefaultSettingsPage = lazy(() => import('./pages/apm/settings/DefaultSettingsPage').then((m) => ({ default: m.ApmDefaultSettingsPage })));
const IngestionControlPage = lazy(() => import('./pages/apm/settings/IngestionControlPage').then((m) => ({ default: m.IngestionControlPage })));
const SpanPipelinesPage = lazy(() => import('./pages/apm/settings/PipelinesPage').then((m) => ({ default: m.SpanPipelinesPage })));
const GenerateSpanMetricsPage = lazy(() => import('./pages/apm/settings/GenerateMetricsPage').then((m) => ({ default: m.GenerateSpanMetricsPage })));
const RetentionFiltersPage = lazy(() => import('./pages/apm/settings/RetentionFiltersPage').then((m) => ({ default: m.RetentionFiltersPage })));
const ApmHome = lazy(() => import('./pages/apm/ApmHome').then((m) => ({ default: m.ApmHome })));
const ServicePage = lazy(() => import('./pages/apm/service/ServicePage').then((m) => ({ default: m.ServicePage })));
const InstrumentPage = lazy(() => import('./pages/apm/InstrumentPage').then((m) => ({ default: m.InstrumentPage })));
const CodeSecurityLayout = lazy(() => import('./pages/codeSecurity/CodeSecurityLayout').then((m) => ({ default: m.CodeSecurityLayout })));
const CodeSecuritySummary = lazy(() => import('./pages/codeSecurity/SummaryPage').then((m) => ({ default: m.SummaryPage })));
const CodeSecurityVulnerabilities = lazy(() => import('./pages/codeSecurity/VulnerabilitiesPage').then((m) => ({ default: m.VulnerabilitiesPage })));
const DetectionCoveragePage = lazy(() => import('./pages/codeSecurity/CoveragePages').then((m) => ({ default: m.DetectionCoveragePage })));
const CodeSecurityInventory = lazy(() => import('./pages/codeSecurity/CoveragePages').then((m) => ({ default: m.InventoryPage })));
const PrSecurityPage = lazy(() => import('./pages/codeSecurity/CoveragePages').then((m) => ({ default: m.PrSecurityPage })));
const CodeSecurityRepositories = lazy(() => import('./pages/codeSecurity/CoveragePages').then((m) => ({ default: m.RepositoriesPage })));
const CodeSecuritySettings = lazy(() => import('./pages/codeSecurity/SettingsPage').then((m) => ({ default: m.SettingsPage })));
const SpanExplorer = lazy(() => import('./pages/apm/explorer/SpanExplorer').then((m) => ({ default: m.SpanExplorer })));
const IncidentPage = lazy(() => import('./pages/incidents/IncidentPage').then((m) => ({ default: m.IncidentPage })));
const CiLayout = lazy(() => import('./pages/delivery/DeliveryLayout').then((m) => ({ default: m.CiLayout })));
const DeliveryLayout = lazy(() => import('./pages/delivery/DeliveryLayout').then((m) => ({ default: m.DeliveryLayout })));
const DoraPage = lazy(() => import('./pages/delivery/DoraPage').then((m) => ({ default: m.DoraPage })));
const DeploymentGatesLayout = lazy(() => import('./pages/delivery/DeploymentGatesPage').then((m) => ({ default: m.DeploymentGatesLayout })));
const EvaluationsTab = lazy(() => import('./pages/delivery/DeploymentGatesPage').then((m) => ({ default: m.EvaluationsTab })));
const GatesTab = lazy(() => import('./pages/delivery/DeploymentGatesPage').then((m) => ({ default: m.GatesTab })));
const PrGatesPage = lazy(() => import('./pages/delivery/PrGatesPage').then((m) => ({ default: m.PrGatesPage })));
const CiExplorerPage = lazy(() => import('./pages/delivery/ExplorerPage').then((m) => ({ default: m.ExplorerPage })));
const FlakyPage = lazy(() => import('./pages/delivery/FlakyPage').then((m) => ({ default: m.FlakyPage })));
const CiOverviewPage = lazy(() => import('./pages/delivery/OverviewPage').then((m) => ({ default: m.OverviewPage })));
const CiSettingsPage = lazy(() => import('./pages/delivery/SettingsPage').then((m) => ({ default: m.SettingsPage })));
const DowntimesPage = lazy(() => import('./pages/monitors/DowntimesPage').then((m) => ({ default: m.DowntimesPage })));
const MonitorEditor = lazy(() => import('./pages/monitors/MonitorEditor').then((m) => ({ default: m.MonitorEditor })));
const MonitorListPage = lazy(() => import('./pages/monitors/MonitorListPage').then((m) => ({ default: m.MonitorListPage })));
const MonitorsLayout = lazy(() => import('./pages/monitors/MonitorsLayout').then((m) => ({ default: m.MonitorsLayout })));
const MonitorStatusPage = lazy(() => import('./pages/monitors/MonitorStatusPage').then((m) => ({ default: m.MonitorStatusPage })));
const NewMonitorPage = lazy(() => import('./pages/monitors/NewMonitorPage').then((m) => ({ default: m.NewMonitorPage })));
const QualityPage = lazy(() => import('./pages/monitors/QualityPage').then((m) => ({ default: m.QualityPage })));
const TemplatesPage = lazy(() => import('./pages/monitors/TemplatesPage').then((m) => ({ default: m.TemplatesPage })));
const TriggeredPage = lazy(() => import('./pages/monitors/TriggeredPage').then((m) => ({ default: m.TriggeredPage })));
const ApplicationsPage = lazy(() => import('./pages/llm/ApplicationsPage').then((m) => ({ default: m.ApplicationsPage })));
const CostPage = lazy(() => import('./pages/llm/CostPage').then((m) => ({ default: m.CostPage })));
const EvaluationsPage = lazy(() => import('./pages/llm/EvaluationsPage').then((m) => ({ default: m.EvaluationsPage })));
const LlmLayout = lazy(() => import('./pages/llm/LlmLayout').then((m) => ({ default: m.LlmLayout })));
const LlmTracesPage = lazy(() => import('./pages/llm/LlmTracesPage').then((m) => ({ default: m.LlmTracesPage })));
const CorrectionsPage = lazy(() => import('./pages/slo/CorrectionsPage').then((m) => ({ default: m.CorrectionsPage })));
const SloEditor = lazy(() => import('./pages/slo/SloEditor').then((m) => ({ default: m.SloEditor })));
const SloLayout = lazy(() => import('./pages/slo/SloLayout').then((m) => ({ default: m.SloLayout })));
const SloListPage = lazy(() => import('./pages/slo/SloListPage').then((m) => ({ default: m.SloListPage })));
const IncidentsPage = lazy(() => import('./pages/incidents/IncidentsPage').then((m) => ({ default: m.IncidentsPage })));
const PublicStatusPage = lazy(() => import('./pages/statusPages/PublicStatusPage').then((m) => ({ default: m.PublicStatusPage })));
const StatusPageEditorPage = lazy(() => import('./pages/statusPages/StatusPageEditorPage').then((m) => ({ default: m.StatusPageEditorPage })));
const StatusPagePage = lazy(() => import('./pages/statusPages/StatusPagePage').then((m) => ({ default: m.StatusPagePage })));
const StatusPagesPage = lazy(() => import('./pages/statusPages/StatusPagesPage').then((m) => ({ default: m.StatusPagesPage })));
const AskAssistPanel = lazy(() => import('./pages/assist/AskAssistPanel').then((m) => ({ default: m.AskAssistPanel })));
const AgentEditorPage = lazy(() => import('./pages/assist/Agents').then((m) => ({ default: m.AgentEditorPage })));
const AgentRunPage = lazy(() => import('./pages/assist/Agents').then((m) => ({ default: m.AgentRunPage })));
const AgentsPage = lazy(() => import('./pages/assist/Agents').then((m) => ({ default: m.AgentsPage })));
const NewAgentPage = lazy(() => import('./pages/assist/Agents').then((m) => ({ default: m.NewAgentPage })));
const SkillsLibraryPage = lazy(() => import('./pages/assist/Agents').then((m) => ({ default: m.SkillsLibraryPage })));
const CodeAdminSettings = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeAdminSettings })));
const CodeAutomations = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeAutomations })));
const CodeLayout = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeLayout })));
const CodeRepositories = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeRepositories })));
const CodeSessionPage = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeSessionPage })));
const CodeSessions = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeSessions })));
const CodeSettingsLayout = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeSettingsLayout })));
const CodeUsagePage = lazy(() => import('./pages/assist/Code').then((m) => ({ default: m.CodeUsagePage })));
const CreditsPage = lazy(() => import('./pages/assist/CreditsUsage').then((m) => ({ default: m.CreditsPage })));
const UsagePage = lazy(() => import('./pages/assist/CreditsUsage').then((m) => ({ default: m.UsagePage })));
const InvestigationLayout = lazy(() => import('./pages/assist/Investigation').then((m) => ({ default: m.InvestigationLayout })));
const InvestigationList = lazy(() => import('./pages/assist/Investigation').then((m) => ({ default: m.InvestigationList })));
const InvestigationMonitors = lazy(() => import('./pages/assist/Investigation').then((m) => ({ default: m.InvestigationMonitors })));
const InvestigationReports = lazy(() => import('./pages/assist/Investigation').then((m) => ({ default: m.InvestigationReports })));
const InvestigationRun = lazy(() => import('./pages/assist/Investigation').then((m) => ({ default: m.InvestigationRun })));
const NewInvestigation = lazy(() => import('./pages/assist/Investigation').then((m) => ({ default: m.NewInvestigation })));
const InvestigationSettingsLayout = lazy(() => import('./pages/assist/InvestigationSettings').then((m) => ({ default: m.InvestigationSettingsLayout })));
const KnowledgeBasePage = lazy(() => import('./pages/assist/InvestigationSettings').then((m) => ({ default: m.KnowledgeBasePage })));
const MemoriesPage = lazy(() => import('./pages/assist/InvestigationSettings').then((m) => ({ default: m.MemoriesPage })));
const NotificationsPage = lazy(() => import('./pages/assist/InvestigationSettings').then((m) => ({ default: m.NotificationsPage })));
const RateLimitsPage = lazy(() => import('./pages/assist/InvestigationSettings').then((m) => ({ default: m.RateLimitsPage })));
const SourceCodePage = lazy(() => import('./pages/assist/InvestigationSettings').then((m) => ({ default: m.SourceCodePage })));
const SecurityAnalystPage = lazy(() => import('./pages/assist/SecurityAnalyst').then((m) => ({ default: m.SecurityAnalystPage })));
const SecurityRunPage = lazy(() => import('./pages/assist/SecurityAnalyst').then((m) => ({ default: m.SecurityRunPage })));
const ChatPage = lazy(() => import('./pages/assist/ChatPage').then((m) => ({ default: m.ChatPage })));
const AssistReportsPage = lazy(() => import('./pages/assist/ReportsPage').then((m) => ({ default: m.AssistReportsPage })));
const AssistSettingsPage = lazy(() => import('./pages/assist/SettingsPage').then((m) => ({ default: m.AssistSettingsPage })));
const AssistProviderPage = lazy(() => import('./pages/settings/AssistProviderPage').then((m) => ({ default: m.AssistProviderPage })));
const OnCallAnalyticsPage = lazy(() => import('./pages/onCall/AnalyticsPage').then((m) => ({ default: m.AnalyticsPage })));
const OnCallLayout = lazy(() => import('./pages/onCall/OnCallLayout').then((m) => ({ default: m.OnCallLayout })));
const OnCallPagesPage = lazy(() => import('./pages/onCall/PagesPage').then((m) => ({ default: m.PagesPage })));
const OnCallPoliciesPage = lazy(() => import('./pages/onCall/PoliciesPage').then((m) => ({ default: m.PoliciesPage })));
const OnCallProfilePage = lazy(() => import('./pages/onCall/ProfilePage').then((m) => ({ default: m.ProfilePage })));
const OnCallScheduleEditor = lazy(() => import('./pages/onCall/ScheduleEditor').then((m) => ({ default: m.ScheduleEditor })));
const OnCallSchedulesPage = lazy(() => import('./pages/onCall/SchedulesPage').then((m) => ({ default: m.SchedulesPage })));
const OnCallSummaryPage = lazy(() => import('./pages/onCall/SummaryPage').then((m) => ({ default: m.SummaryPage })));
const OnCallTeamsPage = lazy(() => import('./pages/onCall/TeamsPage').then((m) => ({ default: m.OnCallTeamsPage })));
const RumLayout = lazy(() => import('./pages/rum/RumLayout').then((m) => ({ default: m.RumLayout })));
const RumSummaryPage = lazy(() => import('./pages/rum/RumSummaryPage').then((m) => ({ default: m.RumSummaryPage })));
const RumOperationsPage = lazy(() => import('./pages/rum/RumOperationsPage').then((m) => ({ default: m.RumOperationsPage })));
const RumExplorerPage = lazy(() => import('./pages/rum/RumExplorerPage').then((m) => ({ default: m.RumExplorerPage })));
const RumApplicationsPage = lazy(() => import('./pages/rum/RumApplicationsPage').then((m) => ({ default: m.RumApplicationsPage })));
const RumApplicationPage = lazy(() => import('./pages/rum/RumApplicationPage').then((m) => ({ default: m.RumApplicationPage })));
const ProductAnalyticsLayout = lazy(() => import('./pages/rum/ProductAnalyticsPage').then((m) => ({ default: m.ProductAnalyticsLayout })));
const ProductAnalyticsPage = lazy(() => import('./pages/rum/ProductAnalyticsPage').then((m) => ({ default: m.ProductAnalyticsPage })));
const SessionReplayLayout = lazy(() => import('./pages/rum/replay/SessionReplayLayout').then((m) => ({ default: m.SessionReplayLayout })));
const SecurityLayout = lazy(() => import('./pages/security/SecurityLayout').then((m) => ({ default: m.SecurityLayout })));
const SiemLayout = lazy(() => import('./pages/security/SecurityLayout').then((m) => ({ default: m.SiemLayout })));
const SecurityOverviewPage = lazy(() => import('./pages/security/OverviewPage').then((m) => ({ default: m.SecurityOverviewPage })));
const InboxPage = lazy(() => import('./pages/security/InboxPage').then((m) => ({ default: m.InboxPage })));
const AppsecSignalsPage = lazy(() => import('./pages/security/SignalsPage').then((m) => ({ default: m.AppsecSignalsPage })));
const SignalsPage = lazy(() => import('./pages/security/SignalsPage').then((m) => ({ default: m.SignalsPage })));
const SiemSignalsPage = lazy(() => import('./pages/security/SignalsPage').then((m) => ({ default: m.SiemSignalsPage })));
const FeedPage = lazy(() => import('./pages/security/FeedPage').then((m) => ({ default: m.FeedPage })));
const SiemOverviewPage = lazy(() => import('./pages/security/SiemOverviewPage').then((m) => ({ default: m.SiemOverviewPage })));
const ContentPacksPage = lazy(() => import('./pages/security/ContentPacksPage').then((m) => ({ default: m.ContentPacksPage })));
const RuleEditorPage = lazy(() => import('./pages/security/RulesPage').then((m) => ({ default: m.RuleEditorPage })));
const RulesPage = lazy(() => import('./pages/security/RulesPage').then((m) => ({ default: m.RulesPage })));
const SiemSettingsPage = lazy(() => import('./pages/security/SiemSettingsPage').then((m) => ({ default: m.SiemSettingsPage })));
const CloudSecurityLayout = lazy(() => import('./pages/security/cloud/CloudSecurityLayout').then((m) => ({ default: m.CloudSecurityLayout })));
const AppsecSetupPage = lazy(() => import('./pages/security/SetupPages').then((m) => ({ default: m.AppsecSetupPage })));
const CloudSecuritySetupPage = lazy(() => import('./pages/security/SetupPages').then((m) => ({ default: m.CloudSecuritySetupPage })));
const WorkloadSetupPage = lazy(() => import('./pages/security/SetupPages').then((m) => ({ default: m.WorkloadSetupPage })));
const AppsecLayout = lazy(() => import('./pages/security/appsec/AppsecLayout').then((m) => ({ default: m.AppsecLayout })));
const WorkloadLayout = lazy(() => import('./pages/security/workload/WorkloadLayout').then((m) => ({ default: m.WorkloadLayout })));
const WorkloadOverviewPage = lazy(() => import('./pages/security/workload/OverviewPage').then((m) => ({ default: m.WorkloadOverviewPage })));
const WorkloadSignalsPage = lazy(() => import('./pages/security/workload/SignalsPage').then((m) => ({ default: m.WorkloadSignalsPage })));
const AgentEventsPage = lazy(() => import('./pages/security/workload/InvestigatePage').then((m) => ({ default: m.AgentEventsPage })));
const WorkloadFindingsPage = lazy(() => import('./pages/security/workload/FindingsPage').then((m) => ({ default: m.WorkloadFindingsPage })));
const CoveragePage = lazy(() => import('./pages/security/workload/InventoryPages').then((m) => ({ default: m.CoveragePage })));
const HostsContainersPage = lazy(() => import('./pages/security/workload/InventoryPages').then((m) => ({ default: m.HostsContainersPage })));
const WpServerlessPage = lazy(() => import('./pages/security/workload/InventoryPages').then((m) => ({ default: m.ServerlessPage })));
const AgentConfigurationPage = lazy(() => import('./pages/security/workload/PoliciesPages').then((m) => ({ default: m.AgentConfigurationPage })));
const FindingRulesPage = lazy(() => import('./pages/security/workload/PoliciesPages').then((m) => ({ default: m.FindingRulesPage })));
const WorkloadDetectionRulesPage = lazy(() => import('./pages/security/workload/PoliciesPages').then((m) => ({ default: m.WorkloadDetectionRulesPage })));
const AiGuardLayout = lazy(() => import('./pages/security/aiGuard/AiGuardLayout').then((m) => ({ default: m.AiGuardLayout })));
const AiGuardInvestigatePage = lazy(() => import('./pages/security/aiGuard/InvestigatePage').then((m) => ({ default: m.AiGuardInvestigatePage })));
const AiGuardSignalsPage = lazy(() => import('./pages/security/aiGuard/SignalsPage').then((m) => ({ default: m.AiGuardSignalsPage })));
const AiGuardDiscoverPage = lazy(() => import('./pages/security/aiGuard/DiscoverPage').then((m) => ({ default: m.AiGuardDiscoverPage })));
const AiGuardPlaygroundPage = lazy(() => import('./pages/security/aiGuard/PlaygroundPage').then((m) => ({ default: m.AiGuardPlaygroundPage })));
const AiGuardSettingsPage = lazy(() => import('./pages/security/aiGuard/SettingsPage').then((m) => ({ default: m.AiGuardSettingsPage })));
const AppsecOverviewPage = lazy(() => import('./pages/security/appsec/OverviewPage').then((m) => ({ default: m.AppsecOverviewPage })));
const ApiFindingsPage = lazy(() => import('./pages/security/appsec/FindingsPages').then((m) => ({ default: m.ApiFindingsPage })));
const CompliancePage = lazy(() => import('./pages/security/appsec/FindingsPages').then((m) => ({ default: m.CompliancePage })));
const AppsecUsersPage = lazy(() => import('./pages/security/appsec/InvestigatePages').then((m) => ({ default: m.AppsecUsersPage })));
const AttackersPage = lazy(() => import('./pages/security/appsec/InvestigatePages').then((m) => ({ default: m.AttackersPage })));
const SecurityTracesPage = lazy(() => import('./pages/security/appsec/InvestigatePages').then((m) => ({ default: m.SecurityTracesPage })));
const AppsecServicesPage = lazy(() => import('./pages/security/appsec/InventoryPages').then((m) => ({ default: m.AppsecServicesPage })));
const EndpointsPage = lazy(() => import('./pages/security/appsec/InventoryPages').then((m) => ({ default: m.EndpointsPage })));
const SensitiveDataFindingsPage = lazy(() => import('./pages/sensitiveDataScanner/FindingsPage').then((m) => ({ default: m.SensitiveDataFindingsPage })));
const SensitiveDataScannerPage = lazy(() => import('./pages/sensitiveDataScanner/SettingsPage').then((m) => ({ default: m.SensitiveDataScannerPage })));
const AppsecRulesPage = lazy(() => import('./pages/security/appsec/PoliciesPages').then((m) => ({ default: m.AppsecRulesPage })));
const BusinessLogicPage = lazy(() => import('./pages/security/appsec/PoliciesPages').then((m) => ({ default: m.BusinessLogicPage })));
const DenylistPage = lazy(() => import('./pages/security/appsec/PoliciesPages').then((m) => ({ default: m.DenylistPage })));
const InAppWafPage = lazy(() => import('./pages/security/appsec/PoliciesPages').then((m) => ({ default: m.InAppWafPage })));
const PasslistPage = lazy(() => import('./pages/security/appsec/PoliciesPages').then((m) => ({ default: m.PasslistPage })));
const SensitiveDataPage = lazy(() => import('./pages/security/appsec/PoliciesPages').then((m) => ({ default: m.SensitiveDataPage })));
const CloudSummaryPage = lazy(() => import('./pages/security/cloud/SummaryPage').then((m) => ({ default: m.CloudSummaryPage })));
const InfraVulnerabilitiesPage = lazy(() => import('./pages/security/cloud/FindingsPages').then((m) => ({ default: m.InfraVulnerabilitiesPage })));
const MisconfigurationsPage = lazy(() => import('./pages/security/cloud/FindingsPages').then((m) => ({ default: m.MisconfigurationsPage })));
const CloudInboxPage = lazy(() => import('./pages/security/cloud/InventoryPages').then((m) => ({ default: m.CloudInboxPage })));
const CveExplorerPage = lazy(() => import('./pages/security/cloud/InventoryPages').then((m) => ({ default: m.CveExplorerPage })));
const PackagesPage = lazy(() => import('./pages/security/cloud/InventoryPages').then((m) => ({ default: m.PackagesPage })));
const ResourcesPage = lazy(() => import('./pages/security/cloud/InventoryPages').then((m) => ({ default: m.ResourcesPage })));
const RecordingsPage = lazy(() => import('./pages/rum/replay/RecordingsPage').then((m) => ({ default: m.RecordingsPage })));
const ReplayPlayerPage = lazy(() => import('./pages/rum/replay/ReplayPlayerPage').then((m) => ({ default: m.ReplayPlayerPage })));
const PlaylistPage = lazy(() => import('./pages/rum/replay/PlaylistsPage').then((m) => ({ default: m.PlaylistPage })));
const PlaylistsPage = lazy(() => import('./pages/rum/replay/PlaylistsPage').then((m) => ({ default: m.PlaylistsPage })));
const HeatmapsPage = lazy(() => import('./pages/rum/replay/HeatmapsPage').then((m) => ({ default: m.HeatmapsPage })));
const BrowserTestCreatePage = lazy(() => import('./pages/synthetics/SyntheticTestEditor').then((m) => ({ default: m.BrowserTestCreatePage })));
const SyntheticTestEditor = lazy(() => import('./pages/synthetics/SyntheticTestEditor').then((m) => ({ default: m.SyntheticTestEditor })));
const ApiTemplatesPage = lazy(() => import('./pages/synthetics/NewTest').then((m) => ({ default: m.ApiTemplatesPage })));
const SyntheticTestPage = lazy(() => import('./pages/synthetics/SyntheticTestPage').then((m) => ({ default: m.SyntheticTestPage })));
const SyntheticTestsPage = lazy(() => import('./pages/synthetics/SyntheticTestsPage').then((m) => ({ default: m.SyntheticTestsPage })));
const SyntheticsLayout = lazy(() => import('./pages/synthetics/SyntheticsLayout').then((m) => ({ default: m.SyntheticsLayout })));
const SyntheticsNotAvailable = lazy(() => import('./pages/synthetics/SyntheticsLayout').then((m) => ({ default: m.SyntheticsNotAvailable })));
const SyntheticsOverviewPage = lazy(() => import('./pages/synthetics/SyntheticsOverviewPage').then((m) => ({ default: m.SyntheticsOverviewPage })));
const TestSuitesPage = lazy(() => import('./pages/synthetics/TestSuitesPage').then((m) => ({ default: m.TestSuitesPage })));
const SuiteEditorPage = lazy(() => import('./pages/synthetics/SuiteEditorPage').then((m) => ({ default: m.SuiteEditorPage })));
const ResultsExplorerPage = lazy(() => import('./pages/synthetics/ResultsExplorerPage').then((m) => ({ default: m.ResultsExplorerPage })));
const TestCoveragePage = lazy(() => import('./pages/synthetics/TestCoveragePage').then((m) => ({ default: m.TestCoveragePage })));
const AiTestingLayout = lazy(() => import('./pages/synthetics/aiTesting/AiTestingLayout').then((m) => ({ default: m.AiTestingLayout })));
const AiTestingHome = lazy(() => import('./pages/synthetics/aiTesting/AiTestingHome').then((m) => ({ default: m.AiTestingHome })));
const AiTestingJobPage = lazy(() => import('./pages/synthetics/aiTesting/AiTestingPages').then((m) => ({ default: m.AiTestingJobPage })));
const AiTestingJobsPage = lazy(() => import('./pages/synthetics/aiTesting/AiTestingPages').then((m) => ({ default: m.AiTestingJobsPage })));
const AiTestingProfilesPage = lazy(() => import('./pages/synthetics/aiTesting/AiTestingPages').then((m) => ({ default: m.AiTestingProfilesPage })));
const AiTestingReviewPage = lazy(() => import('./pages/synthetics/aiTesting/AiTestingPages').then((m) => ({ default: m.AiTestingReviewPage })));
const ContinuousTestingSettings = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.ContinuousTestingSettings })));
const DefaultSettingsPage = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.DefaultSettingsPage })));
const GlobalVariablesPage = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.GlobalVariablesPage })));
const MobileApplicationsSettings = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.MobileApplicationsSettings })));
const SyntheticsDowntimesSettings = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.SyntheticsDowntimesSettings })));
const SyntheticsIntegrationSettings = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.SyntheticsIntegrationSettings })));
const SyntheticsPrivateLocations = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.SyntheticsPrivateLocations })));
const SyntheticsProfilesSettings = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.SyntheticsProfilesSettings })));
const SyntheticsSettingsLayout = lazy(() => import('./pages/synthetics/SyntheticsSettings').then((m) => ({ default: m.SyntheticsSettingsLayout })));
const CreateFlagPage = lazy(() => import('./pages/featureFlags/CreateFlagPage').then((m) => ({ default: m.CreateFlagPage })));
const EnvironmentsPage = lazy(() => import('./pages/featureFlags/EnvironmentsPage').then((m) => ({ default: m.EnvironmentsPage })));
const FeatureFlagsLayout = lazy(() => import('./pages/featureFlags/FeatureFlagsPage').then((m) => ({ default: m.FeatureFlagsLayout })));
const FlagsOverview = lazy(() => import('./pages/featureFlags/FeatureFlagsPage').then((m) => ({ default: m.FlagsOverview })));
const FlagDetailPage = lazy(() => import('./pages/featureFlags/FlagDetailPage').then((m) => ({ default: m.FlagDetailPage })));
const FlagHistoryPage = lazy(() => import('./pages/featureFlags/FlagHistoryPage').then((m) => ({ default: m.FlagHistoryPage })));
const AuditTrailPage = lazy(() => import('./pages/settings/AuditTrailPage').then((m) => ({ default: m.AuditTrailPage })));
const LoginMethodsPage = lazy(() => import('./pages/settings/LoginMethodsPage').then((m) => ({ default: m.LoginMethodsPage })));
const OrgComingSoon = lazy(() => import('./pages/settings/OrgSettingsLayout').then((m) => ({ default: m.OrgComingSoon })));
const OrgSettingsLayout = lazy(() => import('./pages/settings/OrgSettingsLayout').then((m) => ({ default: m.OrgSettingsLayout })));
const PersonalSettings = lazy(() => import('./pages/settings/PersonalSettings').then((m) => ({ default: m.PersonalSettings })));
const RolesPage = lazy(() => import('./pages/settings/SamlMappingsPage').then((m) => ({ default: m.RolesPage })));
const SamlMappingsPage = lazy(() => import('./pages/settings/SamlMappingsPage').then((m) => ({ default: m.SamlMappingsPage })));
const TeamsPage = lazy(() => import('./pages/settings/TeamsPage').then((m) => ({ default: m.TeamsPage })));
const UsersPage = lazy(() => import('./pages/settings/UsersPage').then((m) => ({ default: m.UsersPage })));
const AuthGate = lazy(() => import('./pages/auth/AuthGate').then((m) => ({ default: m.AuthGate })));
const LinkPage = lazy(() => import('./pages/auth/LinkPage').then((m) => ({ default: m.LinkPage })));
const LoginPage = lazy(() => import('./pages/auth/LoginPage').then((m) => ({ default: m.LoginPage })));
const DashboardListPage = lazy(() => import('./pages/dashboards/list/DashboardListPage').then((m) => ({ default: m.DashboardListPage })));
const SharedDashboardsPage = lazy(() => import('./pages/dashboards/list/DashboardListPage').then((m) => ({ default: m.SharedDashboardsPage })));
const DashboardPage = lazy(() => import('./pages/dashboards/view/DashboardPage').then((m) => ({ default: m.DashboardPage })));
const ReportsPage = lazy(() => import('./pages/dashboards/reports/ReportsPage').then((m) => ({ default: m.ReportsPage })));
const SheetsListPage = lazy(() => import('./pages/sheets/SheetsListPage').then((m) => ({ default: m.SheetsListPage })));
const SpreadsheetPage = lazy(() => import('./pages/sheets/SpreadsheetPage').then((m) => ({ default: m.SpreadsheetPage })));
const NotebookListPage = lazy(() => import('./pages/notebooks/NotebookListPage').then((m) => ({ default: m.NotebookListPage })));
const NotebookReportsPage = lazy(() => import('./pages/notebooks/NotebookListPage').then((m) => ({ default: m.NotebookReportsPage })));
const NotebookTemplatesPage = lazy(() => import('./pages/notebooks/NotebookListPage').then((m) => ({ default: m.NotebookTemplatesPage })));
const NotebookPage = lazy(() => import('./pages/notebooks/NotebookPage').then((m) => ({ default: m.NotebookPage })));
const ErrorTrackingLayout = lazy(() => import('./pages/errors/ErrorTrackingLayout').then((m) => ({ default: m.ErrorTrackingLayout })));
const IssuesPage = lazy(() => import('./pages/errors/IssuesPage').then((m) => ({ default: m.IssuesPage })));
const ChangesPage = lazy(() => import('./pages/infrastructure/ChangesPage').then((m) => ({ default: m.ChangesPage })));
const ResourceChangesPage = lazy(() => import('./pages/infrastructure/ResourceChangesPage').then((m) => ({ default: m.ResourceChangesPage })));
const ResourceCatalogPage = lazy(() => import('./pages/infrastructure/ResourceCatalogPage').then((m) => ({ default: m.ResourceCatalogPage })));
const ResourcesLayout = lazy(() => import('./pages/infrastructure/ResourcesLayout').then((m) => ({ default: m.ResourcesLayout })));
const CloudCostComingSoon = lazy(() => import('./pages/cloudCost/CloudCostLayout').then((m) => ({ default: m.CloudCostComingSoon })));
const CloudCostLayout = lazy(() => import('./pages/cloudCost/CloudCostLayout').then((m) => ({ default: m.CloudCostLayout })));
const CloudCostOverviewPage = lazy(() => import('./pages/cloudCost/OverviewPage').then((m) => ({ default: m.OverviewPage })));
const ContainersCostPage = lazy(() => import('./pages/cloudCost/ContainersCostPage').then((m) => ({ default: m.ContainersCostPage })));
const CostBoardPage = lazy(() => import('./pages/cloudCost/CostBoardPage').then((m) => ({ default: m.CostBoardPage })));
const AiCostsPage = lazy(() => import('./pages/cloudCost/AiCostsPage').then((m) => ({ default: m.AiCostsPage })));
const CostMapPage = lazy(() => import('./pages/cloudCost/CostMapPage').then((m) => ({ default: m.CostMapPage })));
const CostExplorerPage = lazy(() => import('./pages/cloudCost/CostExplorerPage').then((m) => ({ default: m.CostExplorerPage })));
const CostTagsPage = lazy(() => import('./pages/cloudCost/CostTagsPage').then((m) => ({ default: m.CostTagsPage })));
const BudgetsPage = lazy(() => import('./pages/cloudCost/BudgetsPage').then((m) => ({ default: m.BudgetsPage })));
const BudgetDetailPage = lazy(() => import('./pages/cloudCost/BudgetDetailPage').then((m) => ({ default: m.BudgetDetailPage })));
const BudgetEditorPage = lazy(() => import('./pages/cloudCost/BudgetEditorPage').then((m) => ({ default: m.BudgetEditorPage })));
const ConnectAwsBillPage = lazy(() => import('./pages/cloudCost/ConnectBillPage').then((m) => ({ default: m.ConnectAwsBillPage })));
const ConnectAzureBillPage = lazy(() => import('./pages/cloudCost/ConnectBillPage').then((m) => ({ default: m.ConnectAzureBillPage })));
const ProvidersPage = lazy(() => import('./pages/cloudCost/ProvidersPage').then((m) => ({ default: m.ProvidersPage })));
const CommitmentsPage = lazy(() => import('./pages/cloudCost/CommitmentsPage').then((m) => ({ default: m.CommitmentsPage })));
const UnitCostsPage = lazy(() => import('./pages/cloudCost/UnitCostsPage').then((m) => ({ default: m.UnitCostsPage })));
const CostRecommendationsPage = lazy(() => import('./pages/cloudCost/RecommendationsPage').then((m) => ({ default: m.RecommendationsPage })));
const PoliciesPage = lazy(() => import('./pages/infrastructure/PoliciesPage').then((m) => ({ default: m.PoliciesPage })));
const PolicyDetailPage = lazy(() => import('./pages/infrastructure/PolicyDetailPage').then((m) => ({ default: m.PolicyDetailPage })));
const PolicyEditorPage = lazy(() => import('./pages/infrastructure/PolicyEditorPage').then((m) => ({ default: m.PolicyEditorPage })));
const TagCoveragePage = lazy(() => import('./pages/infrastructure/TaggingPage').then((m) => ({ default: m.TagCoveragePage })));
const TaggingPoliciesPage = lazy(() => import('./pages/infrastructure/TaggingPage').then((m) => ({ default: m.TaggingPoliciesPage })));
const TaggingPolicyEditorPage = lazy(() => import('./pages/infrastructure/TaggingPolicyEditorPage').then((m) => ({ default: m.TaggingPolicyEditorPage })));
const CloudcraftPage = lazy(() => import('./pages/infrastructure/CloudcraftPage').then((m) => ({ default: m.CloudcraftPage })));
const HostsPage = lazy(() => import('./pages/infrastructure/HostsPage').then((m) => ({ default: m.HostsPage })));
const GpuMonitoringPage = lazy(() => import('./pages/gpu/GpuMonitoringPage').then((m) => ({ default: m.GpuMonitoringPage })));
const ServerlessPage = lazy(() => import('./pages/serverless/ServerlessPage').then((m) => ({ default: m.ServerlessPage })));
const SqlEditorPage = lazy(() => import('./pages/sqlEditor/SqlEditorPage').then((m) => ({ default: m.SqlEditorPage })));
const FleetConfigurationPage = lazy(() => import('./pages/fleet/ConfigurationPage').then((m) => ({ default: m.ConfigurationPage })));
const FleetLayout = lazy(() => import('./pages/fleet/FleetLayout').then((m) => ({ default: m.FleetLayout })));
const FleetViewPage = lazy(() => import('./pages/fleet/FleetViewPage').then((m) => ({ default: m.FleetViewPage })));
const FleetUpgradesPage = lazy(() => import('./pages/fleet/UpgradesPage').then((m) => ({ default: m.UpgradesPage })));
const DatabaseMonitoringPage = lazy(() => import('./pages/data/DatabaseMonitoringPage').then((m) => ({ default: m.DatabaseMonitoringPage })));
const DataJobsPage = lazy(() => import('./pages/data/DataJobsPage').then((m) => ({ default: m.DataJobsPage })));
const DataStreamsLayout = lazy(() => import('./pages/dataStreams/DataStreamsLayout').then((m) => ({ default: m.DataStreamsLayout })));
const KafkaConsolePage = lazy(() => import('./pages/dataStreams/KafkaConsolePage').then((m) => ({ default: m.KafkaConsolePage })));
const DataStreamsMap = lazy(() => import('./pages/dataStreams/MapPage').then((m) => ({ default: m.MapPage })));
const DataStreamsMeasure = lazy(() => import('./pages/dataStreams/MeasurePage').then((m) => ({ default: m.MeasurePage })));
const DataStreamsPipelines = lazy(() => import('./pages/dataStreams/PipelinesPage').then((m) => ({ default: m.PipelinesPage })));
const DataStreamsSetup = lazy(() => import('./pages/dataStreams/SetupPage').then((m) => ({ default: m.SetupPage })));
const KubernetesOverview = lazy(() => import('./pages/kubernetes/KubernetesOverview').then((m) => ({ default: m.KubernetesOverview })));
const RemediationPage = lazy(() => import('./pages/kubernetes/RemediationPage').then((m) => ({ default: m.RemediationPage })));
const LiveRolloutsPage = lazy(() => import('./pages/kubernetes/LiveRolloutsPage').then((m) => ({ default: m.LiveRolloutsPage })));
const AutoscalingLayout = lazy(() => import('./pages/kubernetes/autoscaling/AutoscalingLayout').then((m) => ({ default: m.AutoscalingLayout })));
const AutoscalingSummaryPage = lazy(() => import('./pages/kubernetes/autoscaling/SummaryPage').then((m) => ({ default: m.SummaryPage })));
const ClusterScalingPage = lazy(() => import('./pages/kubernetes/autoscaling/ClusterScalingPage').then((m) => ({ default: m.ClusterScalingPage })));
const WorkloadScalingPage = lazy(() => import('./pages/kubernetes/autoscaling/WorkloadScalingPage').then((m) => ({ default: m.WorkloadScalingPage })));
const AutoscalingSetupPage = lazy(() => import('./pages/kubernetes/autoscaling/SetupPage').then((m) => ({ default: m.SetupPage })));
const ProfileEditorPage = lazy(() => import('./pages/kubernetes/autoscaling/ProfileEditorPage').then((m) => ({ default: m.ProfileEditorPage })));
const OrchestrationExplorer = lazy(() => import('./pages/kubernetes/OrchestrationExplorer').then((m) => ({ default: m.OrchestrationExplorer })));
const ProcessMetrics = lazy(() => import('./pages/kubernetes/OrchestrationExplorer').then((m) => ({ default: m.ProcessMetrics })));
const ProfilesLayout = lazy(() => import('./pages/apm/profiles/ProfilesLayout').then((m) => ({ default: m.ProfilesLayout })));
const NetworkLayout = lazy(() => import('./pages/network/NetworkLayout').then((m) => ({ default: m.NetworkLayout })));
const AnalyticsPage = lazy(() => import('./pages/network/AnalyticsPage').then((m) => ({ default: m.AnalyticsPage })));
const NetworkMap = lazy(() => import('./pages/network/NetworkMap').then((m) => ({ default: m.NetworkMap })));
const ProfileExplorer = lazy(() => import('./pages/apm/profiles/ProfileExplorer').then((m) => ({ default: m.ProfileExplorer })));
const ProfilesOverview = lazy(() => import('./pages/apm/profiles/ProfilesOverview').then((m) => ({ default: m.ProfilesOverview })));
const ProfileComparison = lazy(() => import('./pages/apm/profiles/ProfileComparison').then((m) => ({ default: m.ProfileComparison })));
const ProfileInsights = lazy(() => import('./pages/apm/profiles/ProfileInsights').then((m) => ({ default: m.ProfileInsights })));
const CatalogPage = lazy(() => import('./pages/integrations/CatalogPage').then((m) => ({ default: m.CatalogPage })));
const IntegrationsComingSoon = lazy(() => import('./pages/integrations/IntegrationsLayout').then((m) => ({ default: m.IntegrationsComingSoon })));
const IntegrationsLayout = lazy(() => import('./pages/integrations/IntegrationsLayout').then((m) => ({ default: m.IntegrationsLayout })));
const CommunityPage = lazy(() => import('./pages/integrations/CommunityPage').then((m) => ({ default: m.CommunityPage })));
const ReferenceTablePage = lazy(() => import('./pages/integrations/ReferenceTablePage').then((m) => ({ default: m.ReferenceTablePage })));
const ReferenceTablesPage = lazy(() => import('./pages/integrations/ReferenceTablesPage').then((m) => ({ default: m.ReferenceTablesPage })));
const LiveTail = lazy(() => import('./pages/logs/LiveTail').then((m) => ({ default: m.LiveTail })));
const LogExplorer = lazy(() => import('./pages/logs/LogExplorer').then((m) => ({ default: m.LogExplorer })));
const ImportDetailPage = lazy(() => import('./pages/logs/migration/ImportPages').then((m) => ({ default: m.ImportDetailPage })));
const ImportsPage = lazy(() => import('./pages/logs/migration/ImportPages').then((m) => ({ default: m.ImportsPage })));
const NewImportPage = lazy(() => import('./pages/logs/migration/ImportPages').then((m) => ({ default: m.NewImportPage })));
const TranslatePage = lazy(() => import('./pages/logs/migration/TranslatePage').then((m) => ({ default: m.TranslatePage })));
const HomeRedirect = lazy(() => import('./pages/settings/preferences').then((m) => ({ default: m.HomeRedirect })));
const PreferencesEffects = lazy(() => import('./pages/settings/preferences').then((m) => ({ default: m.PreferencesEffects })));
const LogsLayout = lazy(() => import('./pages/logs/LogsLayout').then((m) => ({ default: m.LogsLayout })));
const EventExplorer = lazy(() => import('./pages/events/EventExplorer').then((m) => ({ default: m.EventExplorer })));
const EventsLayout = lazy(() => import('./pages/events/EventsLayout').then((m) => ({ default: m.EventsLayout })));
const EventsSummary = lazy(() => import('./pages/events/EventsLayout').then((m) => ({ default: m.EventsSummary })));
const TriageInbox = lazy(() => import('./pages/events/TriageInbox').then((m) => ({ default: m.TriageInbox })));
const EventGenerateMetricsPage = lazy(() => import('./pages/events/settings/EventSettingsLayout').then((m) => ({ default: m.EventGenerateMetricsPage })));
const EventPipelinesPage = lazy(() => import('./pages/events/settings/EventSettingsLayout').then((m) => ({ default: m.EventPipelinesPage })));
const EventProjectsPage = lazy(() => import('./pages/events/settings/EventSettingsLayout').then((m) => ({ default: m.EventProjectsPage })));
const EventSettingsLayout = lazy(() => import('./pages/events/settings/EventSettingsLayout').then((m) => ({ default: m.EventSettingsLayout })));
const IntelligentCorrelationPage = lazy(() => import('./pages/events/settings/EventSettingsLayout').then((m) => ({ default: m.IntelligentCorrelationPage })));
const CorrelatorsPage = lazy(() => import('./pages/events/settings/CorrelatorsPage').then((m) => ({ default: m.CorrelatorsPage })));
const MaintenanceWindowsPage = lazy(() => import('./pages/events/settings/MaintenanceWindowsPage').then((m) => ({ default: m.MaintenanceWindowsPage })));
const WorkItemAttributesPage = lazy(() => import('./pages/events/settings/WorkItemAttributesPage').then((m) => ({ default: m.WorkItemAttributesPage })));
const PortalLayout = lazy(() => import('./pages/portal/PortalLayout').then((m) => ({ default: m.PortalLayout })));
const PortalHome = lazy(() => import('./pages/portal/PortalHome').then((m) => ({ default: m.PortalHome })));
const PortalSettings = lazy(() => import('./pages/portal/PortalSettings').then((m) => ({ default: m.PortalSettings })));
const PortalSettingsSoon = lazy(() => import('./pages/portal/PortalSettings').then((m) => ({ default: m.PortalSettingsSoon })));
const SettingsConfigurations = lazy(() => import('./pages/portal/SettingsConfigurations').then((m) => ({ default: m.SettingsConfigurations })));
const SettingsSources = lazy(() => import('./pages/portal/SettingsSources').then((m) => ({ default: m.SettingsSources })));
const ScorecardsPage = lazy(() => import('./pages/portal/ScorecardsPage').then((m) => ({ default: m.ScorecardsPage })));
const SurveysPage = lazy(() => import('./pages/portal/surveys/SurveysPage').then((m) => ({ default: m.SurveysPage })));
const SurveyEditorPage = lazy(() => import('./pages/portal/surveys/SurveyEditorPage').then((m) => ({ default: m.SurveyEditorPage })));
const SurveyResultsPage = lazy(() => import('./pages/portal/surveys/SurveyResultsPage').then((m) => ({ default: m.SurveyResultsPage })));
const SurveyRespondPage = lazy(() => import('./pages/portal/surveys/SurveyRespondPage').then((m) => ({ default: m.SurveyRespondPage })));
const ActionsPage = lazy(() => import('./pages/portal/actions/ActionsPage').then((m) => ({ default: m.ActionsPage })));
const ActionEditorPage = lazy(() => import('./pages/portal/actions/ActionEditorPage').then((m) => ({ default: m.ActionEditorPage })));
const ActionRunPage = lazy(() => import('./pages/portal/actions/ActionRunPage').then((m) => ({ default: m.ActionRunPage })));
const SoftwareCatalogPage = lazy(() => import('./pages/portal/catalog/CatalogPage').then((m) => ({ default: m.SoftwareCatalogPage })));
const EntityFormPage = lazy(() => import('./pages/portal/catalog/EntityFormPage').then((m) => ({ default: m.EntityFormPage })));
const CatalogHealth = lazy(() => import('./pages/portal/reports/CatalogHealth').then((m) => ({ default: m.CatalogHealth })));
const ReliabilityOverview = lazy(() => import('./pages/portal/reports/ReliabilityOverview').then((m) => ({ default: m.ReliabilityOverview })));
const ReportsLayout = lazy(() => import('./pages/portal/reports/ReportsLayout').then((m) => ({ default: m.ReportsLayout })));
const ScorecardsPerformance = lazy(() => import('./pages/portal/reports/ScorecardsPerformance').then((m) => ({ default: m.ScorecardsPerformance })));
const TeamsPerformance = lazy(() => import('./pages/portal/reports/TeamsPerformance').then((m) => ({ default: m.TeamsPerformance })));
const AutomationLayout = lazy(() => import('./pages/automation/AutomationLayout').then((m) => ({ default: m.AutomationLayout })));
const WorkflowsIntro = lazy(() => import('./pages/automation/workflows/WorkflowsIntro').then((m) => ({ default: m.WorkflowsIntro })));
const WorkflowsList = lazy(() => import('./pages/automation/workflows/WorkflowsList').then((m) => ({ default: m.WorkflowsList })));
const WorkflowsBlueprints = lazy(() => import('./pages/automation/workflows/WorkflowsBlueprints').then((m) => ({ default: m.WorkflowsBlueprints })));
const WorkflowsAnalytics = lazy(() => import('./pages/automation/workflows/WorkflowsAnalytics').then((m) => ({ default: m.WorkflowsAnalytics })));
const ActionCatalogPage = lazy(() => import('./pages/automation/workflows/ActionCatalogPage').then((m) => ({ default: m.ActionCatalogPage })));
const NewWorkflowPage = lazy(() => import('./pages/automation/workflows/NewWorkflowPage').then((m) => ({ default: m.NewWorkflowPage })));
const WorkflowEditorPage = lazy(() => import('./pages/automation/workflows/WorkflowEditorPage').then((m) => ({ default: m.WorkflowEditorPage })));
const AppsIntro = lazy(() => import('./pages/automation/apps/AppsIntro').then((m) => ({ default: m.AppsIntro })));
const AppsList = lazy(() => import('./pages/automation/apps/AppsList').then((m) => ({ default: m.AppsList })));
const AppsBlueprints = lazy(() => import('./pages/automation/apps/AppsBlueprints').then((m) => ({ default: m.AppsBlueprints })));
const AppBuilderPage = lazy(() => import('./pages/automation/apps/AppBuilderPage').then((m) => ({ default: m.AppBuilderPage })));
const AppViewPage = lazy(() => import('./pages/automation/apps/AppViewPage').then((m) => ({ default: m.AppViewPage })));

function ComingSoon() {
  const { pathname } = useLocation();
  return (
    <>
      <PageHeader>
        <div className="page-tab active">{pathname.slice(1)}</div>
      </PageHeader>
      <div className="placeholder-page">This section hasn't been designed yet.</div>
    </>
  );
}

/** The signed-in application: sidebar, top bar and every product route. */
function Shell() {
  const [nav, setNav] = useNavMode();
  const [asking, setAsking] = useState(false);
  // Charts and canvases read the tokens when they draw: a new theme redraws the page (the data stays cached).
  const theme = useTheme();
  return (
    <TimeProvider>
      <div className="app" data-nav={nav}>
        <Sidebar mode={nav} setMode={setNav} />
        <TopBar onShowNav={nav === 'hidden' ? () => setNav('expanded') : undefined} onAsk={() => setAsking((a) => !a)} />
        <PreferencesEffects />
        <main className="app-content">
          <Suspense fallback={<Loading />}>
            <AskAssistPanel open={asking} onClose={() => setAsking(false)} />
            <Routes key={theme}>
              <Route path="/" element={<HomeRedirect />} />
              <Route path="/logs" element={<LogsLayout />}>
                <Route index element={<LogExplorer />} />
                <Route path="livetail" element={<LiveTail />} />
                <Route path="archive-search" element={<ArchiveSearchPage />} />
              </Route>
              <Route path="/logs/notebooks" element={<Navigate to="/notebooks" replace />} />
              <Route element={<LogsConfigLayout />}>
                <Route path="/logs/archives" element={<ArchivesPage />} />
                <Route path="/logs/indexes" element={<IndexesPage />} />
                <Route path="/logs/pipelines" element={<PipelinesPage />} />
                <Route path="/logs/generate-metrics" element={<GenerateMetricsPage />} />
                <Route path="/logs/attributes" element={<StandardAttributesPage />} />
                <Route path="/logs/data-access" element={<DataAccessPage />} />
                <Route path="/logs/rehydrations" element={<RehydrationsPage />} />
                <Route path="/logs/flex-controls" element={<FlexLogsPage />} />
                <Route path="/logs/import" element={<ImportsPage />} />
                <Route path="/logs/import/new" element={<NewImportPage />} />
                <Route path="/logs/import/:id" element={<ImportDetailPage />} />
                <Route path="/logs/translate" element={<TranslatePage />} />
                <Route path="/logs/migration/import" element={<Navigate to="/logs/import" replace />} />
                <Route path="/logs/migration/translate" element={<Navigate to="/logs/translate" replace />} />
                {LOGS_CONFIG_SLUGS.filter(
                  (slug) =>
                    ![
                      'archives',
                      'rehydrations',
                      'indexes',
                      'pipelines',
                      'generate-metrics',
                      'attributes',
                      'data-access',
                      'flex-controls',
                      'import',
                      'translate',
                      'migration/import',
                      'migration/translate',
                    ].includes(slug),
                ).map((slug) => (
                  <Route key={slug} path={`/logs/${slug}`} element={<LogsConfigComingSoon />} />
                ))}
              </Route>
              <Route path="/errors" element={<ErrorTrackingLayout />}>
                <Route index element={<IssuesPage />} />
              </Route>
              <Route path="/integrations/reference-tables/new" element={<ReferenceTableCreatePage />} />
              <Route path="/integrations/aws" element={<AwsPage />} />
              <Route path="/integrations/kubernetes" element={<KubernetesIntegrationPage />} />
              <Route path="/integrations/slack" element={<SlackPage />} />
              <Route path="/integrations/authentik" element={<AuthentikIntegrationPage />} />
              {/* NetBird became a connector package (integrations/connectors/netbird). */}
              <Route path="/integrations/netbird" element={<Navigate to="/integrations/connectors/netbird" replace />} />
              <Route path="/integrations/connectors/:id" element={<ConnectorPage />} />
              <Route path="/integrations/fleetdm" element={<FleetdmIntegrationPage />} />
              <Route path="/integrations/vanta" element={<VantaIntegrationPage />} />
              <Route path="/integrations/gitlab-audit-events" element={<GitlabAuditIntegrationPage />} />
              <Route path="/integrations/google-workspace" element={<GoogleWorkspaceIntegrationPage />} />
              <Route path="/integrations/aws/add" element={<AddAwsAccountPage />} />
              <Route path="/integrations/azure" element={<AzurePage />} />
              <Route path="/integrations/azure/add" element={<AddAzurePage />} />
              <Route path="/integrations/gcp" element={<GcpPage />} />
              <Route path="/integrations/gcp/add" element={<AddGcpPage />} />
              <Route path="/integrations" element={<IntegrationsLayout />}>
                <Route index element={<CatalogPage />} />
                <Route path="community" element={<CommunityPage />} />
                <Route path="marketplace" element={<Navigate to="/integrations/community" replace />} />
                <Route path="reference-tables" element={<ReferenceTablesPage />} />
                <Route path="reference-tables/:name" element={<ReferenceTablePage />} />
                <Route path="source-code" element={<IntegrationsComingSoon title="Link Source Code" />} />
              </Route>
              <Route path="/fleet" element={<FleetLayout />}>
                <Route index element={<FleetViewPage />} />
                <Route path="configuration" element={<FleetConfigurationPage />} />
                <Route path="upgrades" element={<FleetUpgradesPage />} />
              </Route>
              <Route path="/apm" element={<ApmLayout />}>
                <Route index element={<ApmHome />} />
                <Route path="services/:service" element={<ServicePage />} />
                <Route path="traces" element={<SpanExplorer />} />
                <Route path="endpoints" element={<Navigate to="/portal/catalog?section=endpoint&view=performance" replace />} />
                <Route path="instrument" element={<InstrumentPage />} />
                <Route path="recommendations" element={<Navigate to="/apm?view=recommendations" replace />} />
                <Route path="profiles" element={<ProfilesLayout />}>
                  <Route index element={<ProfileExplorer />} />
                  <Route path="overview" element={<ProfilesOverview />} />
                  <Route path="comparison" element={<ProfileComparison />} />
                  <Route path="insights" element={<ProfileInsights />} />
                </Route>
                <Route path="debugger/*" element={<ApmComingSoon title="Live Debugger" />} />
                <Route path="settings" element={<ApmSettingsLayout />}>
                  <Route index element={<ApmSettingsOverviewPage />} />
                  <Route path="defaults" element={<ApmDefaultSettingsPage />} />
                  <Route path="ingestion" element={<IngestionControlPage />} />
                  <Route path="pipelines" element={<SpanPipelinesPage />} />
                  <Route path="metrics" element={<GenerateSpanMetricsPage />} />
                  <Route path="retention-filters" element={<RetentionFiltersPage />} />
                </Route>
              </Route>
              <Route path="/infrastructure" element={<HostsPage />} />
              <Route path="/infrastructure/map" element={<Navigate to="/infrastructure?view=map" replace />} />
              <Route path="/infrastructure/add" element={<SetupGuidePage kind="infrastructure" />} />
              <Route element={<ResourcesLayout />}>
                <Route path="/infrastructure/catalog" element={<ResourceCatalogPage />} />
                <Route path="/infrastructure/changes" element={<ResourceChangesPage />} />
                <Route path="/infrastructure/change-tracking" element={<ChangesPage />} />
                <Route path="/infrastructure/policies" element={<PoliciesPage />} />
                <Route path="/infrastructure/policies/new" element={<PolicyEditorPage />} />
                <Route path="/infrastructure/policies/:id" element={<PolicyDetailPage />} />
                <Route path="/infrastructure/policies/:id/edit" element={<PolicyEditorPage />} />
                <Route path="/infrastructure/tagging" element={<TagCoveragePage />} />
                <Route path="/infrastructure/tagging/policies" element={<TaggingPoliciesPage />} />
                <Route path="/infrastructure/tagging/policies/new" element={<TaggingPolicyEditorPage />} />
                <Route path="/infrastructure/tagging/policies/:id" element={<TaggingPolicyEditorPage />} />
                <Route path="/cloudcraft" element={<CloudcraftPage />} />
              </Route>
              <Route path="/code-security" element={<CodeSecurityLayout />}>
                <Route index element={<CodeSecuritySummary />} />
                <Route path="vulnerabilities" element={<Navigate to="/code-security/vulnerabilities/libraries" replace />} />
                <Route path="vulnerabilities/:type" element={<CodeSecurityVulnerabilities />} />
                <Route path="repositories" element={<CodeSecurityRepositories />} />
                <Route path="detection-coverage" element={<Navigate to="/code-security/detection-coverage/cves" replace />} />
                <Route path="detection-coverage/:tab" element={<DetectionCoveragePage />} />
                <Route path="inventory" element={<Navigate to="/code-security/inventory/libraries" replace />} />
                <Route path="inventory/:tab" element={<CodeSecurityInventory />} />
                <Route path="pr-security" element={<PrSecurityPage />} />
                <Route path="settings" element={<CodeSecuritySettings />} />
              </Route>
              <Route path="/gpu-monitoring" element={<GpuMonitoringPage view="summary" />} />
              <Route path="/gpu-monitoring/explorer" element={<GpuMonitoringPage view="explorer" />} />
              <Route path="/serverless" element={<ServerlessPage />} />
              <Route path="/ddsql" element={<SqlEditorPage />} />
              <Route path="/data" element={<DatabaseMonitoringPage view="overview" />} />
              <Route path="/data/setup" element={<DatabaseMonitoringPage view="setup" />} />
              <Route path="/data/jobs" element={<DataJobsPage />} />
              <Route path="/data-streams" element={<DataStreamsLayout />}>
                <Route index element={<DataStreamsMap />} />
                <Route path="pipelines" element={<DataStreamsPipelines />} />
                <Route path="measure" element={<DataStreamsMeasure />} />
                <Route path="kafka" element={<KafkaConsolePage />} />
                <Route path="setup" element={<DataStreamsSetup />} />
              </Route>
              <Route path="/databases" element={<Navigate to="/data" replace />} />
              <Route path="/logs/onboarding" element={<SetupGuidePage kind="logs" />} />
              <Route path="/release-notes" element={<ReleaseNotesPage />} />
              <Route path="/kubernetes" element={<KubernetesOverview />} />
              <Route path="/orchestration/explorer" element={<OrchestrationExplorer />} />
              <Route path="/network" element={<NetworkLayout />}>
                <Route index element={<AnalyticsPage />} />
                <Route path="map" element={<NetworkMap />} />
              </Route>
              <Route path="/process" element={<OrchestrationExplorer />} />
              <Route path="/process/metrics" element={<ProcessMetrics />} />
              <Route path="/kubernetes/autoscaling" element={<AutoscalingLayout />}>
                <Route index element={<AutoscalingSummaryPage />} />
                <Route path="clusters" element={<ClusterScalingPage />} />
                <Route path="workloads" element={<WorkloadScalingPage />} />
                <Route path="setup" element={<AutoscalingSetupPage />} />
              </Route>
              <Route path="/kubernetes/autoscaling/profiles/new" element={<ProfileEditorPage />} />
              <Route path="/kubernetes/autoscaling/profiles/:id" element={<ProfileEditorPage />} />
              <Route path="/kubernetes/remediation" element={<RemediationPage />} />
              <Route path="/kubernetes/rollouts" element={<LiveRolloutsPage />} />
              <Route path="/dashboards" element={<DashboardListPage />} />
              <Route path="/dashboards/shared" element={<SharedDashboardsPage />} />
              <Route path="/dashboards/reports" element={<ReportsPage />} />
              <Route path="/dashboards/quick-graph" element={<DashboardListPage quickGraph />} />
              <Route path="/sheets" element={<SheetsListPage />} />
              <Route path="/sheets/:id" element={<SpreadsheetPage />} />
              <Route path="/dashboards/:id" element={<DashboardPage />} />
              <Route path="/notebooks" element={<NotebookListPage />} />
              <Route path="/notebooks/templates" element={<NotebookTemplatesPage />} />
              <Route path="/notebooks/reports" element={<NotebookReportsPage />} />
              <Route path="/notebooks/:id" element={<NotebookPage />} />
              <Route path="/ci" element={<CiLayout />}>
                <Route index element={<CiOverviewPage />} />
                <Route path="explorer" element={<CiExplorerPage />} />
                <Route path="flaky" element={<FlakyPage />} />
                <Route path="settings" element={<CiSettingsPage />} />
              </Route>
              <Route path="/delivery/deployment-gates" element={<DeploymentGatesLayout />}>
                <Route index element={<GatesTab />} />
                <Route path="evaluations" element={<EvaluationsTab />} />
              </Route>
              <Route path="/delivery/pr-gates" element={<PrGatesPage />} />
              <Route path="/delivery" element={<DeliveryLayout />}>
                <Route index element={<Navigate to="/delivery/dora" replace />} />
                <Route path="dora" element={<DoraPage />} />
                <Route path="settings" element={<CiSettingsPage />} />
              </Route>
              <Route path="/monitors" element={<MonitorsLayout />}>
                <Route index element={<MonitorListPage />} />
                <Route path="triggered" element={<TriggeredPage />} />
                <Route path="downtimes" element={<DowntimesPage />} />
                <Route path="quality" element={<QualityPage />} />
              </Route>
              <Route path="/monitors/create" element={<NewMonitorPage />} />
              <Route path="/monitors/create/:type" element={<MonitorEditor />} />
              <Route path="/monitors/templates" element={<TemplatesPage />} />
              <Route path="/monitors/settings" element={<MonitorSettingsPage />} />
              <Route path="/monitors/:id" element={<MonitorStatusPage />} />
              <Route path="/monitors/:id/edit" element={<MonitorEditor />} />
              <Route path="/slo" element={<SloLayout />}>
                <Route index element={<SloListPage />} />
                <Route path="corrections" element={<CorrectionsPage />} />
              </Route>
              <Route path="/slo/create" element={<SloEditor />} />
              <Route path="/slo/:id/edit" element={<SloEditor />} />
              <Route path="/cloud-cost/budgets/new" element={<BudgetEditorPage />} />
              <Route path="/cloud-cost/budgets/:id/edit" element={<BudgetEditorPage />} />
              <Route path="/cloud-cost/settings/aws" element={<ConnectAwsBillPage />} />
              <Route path="/cloud-cost/settings/azure" element={<ConnectAzureBillPage />} />
              <Route path="/cloud-cost" element={<CloudCostLayout />}>
                <Route index element={<CloudCostOverviewPage />} />
                <Route path="containers" element={<ContainersCostPage />} />
                <Route path="gpu" element={<CostBoardPage key="gpu" tab="gpu" />} />
                <Route path="networking" element={<CostBoardPage key="networking" tab="networking" />} />
                <Route path="storage" element={<CostBoardPage key="storage" tab="storage" />} />
                <Route path="saas" element={<CostBoardPage key="saas" tab="saas" />} />
                <Route path="ai" element={<AiCostsPage />} />
                <Route path="map" element={<CostMapPage />} />
                <Route path="explorer" element={<CostExplorerPage />} />
                <Route path="tags" element={<CostTagsPage />} />
                <Route path="budgets" element={<BudgetsPage />} />
                <Route path="budgets/:id" element={<BudgetDetailPage />} />
                <Route path="commitments" element={<CommitmentsPage />} />
                <Route path="unit-costs" element={<UnitCostsPage />} />
                <Route path="recommendations" element={<CostRecommendationsPage />} />
                <Route path="settings" element={<ProvidersPage />} />
                <Route path="*" element={<CloudCostComingSoon />} />
              </Route>
              <Route path="/llm" element={<LlmLayout />}>
                <Route index element={<ApplicationsPage />} />
                <Route path="traces" element={<LlmTracesPage />} />
                <Route path="cost" element={<CostPage />} />
                <Route path="evaluations" element={<EvaluationsPage />} />
                <Route path="setup" element={null} />
              </Route>
              <Route path="/synthetics" element={<SyntheticsLayout />}>
                <Route index element={<SyntheticsOverviewPage />} />
                <Route path="tests" element={<SyntheticTestsPage />} />
                <Route path="suites" element={<TestSuitesPage />} />
                <Route path="suites/new" element={<SuiteEditorPage />} />
                <Route path="suites/:id" element={<SuiteEditorPage />} />
                <Route path="explorer" element={<ResultsExplorerPage />} />
                <Route path="test-coverage" element={<TestCoveragePage />} />
                <Route path="ai-testing" element={<AiTestingLayout />}>
                  <Route index element={<AiTestingHome />} />
                  <Route path="review" element={<AiTestingReviewPage />} />
                  <Route path="jobs" element={<AiTestingJobsPage />} />
                  <Route path="jobs/:id" element={<AiTestingJobPage />} />
                  <Route path="profiles" element={<AiTestingProfilesPage />} />
                </Route>
                <Route
                  path="continuous-testing"
                  element={
                    <SyntheticsNotAvailable title="Continuous Testing isn't available yet">
                      Running tests from CI pipelines isn't available yet. Tests run on their schedule and with Run Test Now; their runs are in the Results Explorer.
                    </SyntheticsNotAvailable>
                  }
                />
              </Route>
              <Route path="/synthetics/settings" element={<SyntheticsSettingsLayout />}>
                <Route index element={<Navigate to="default" replace />} />
                <Route path="default" element={<DefaultSettingsPage />} />
                <Route path="profiles" element={<SyntheticsProfilesSettings />} />
                <Route path="downtimes" element={<SyntheticsDowntimesSettings />} />
                <Route path="variables" element={<GlobalVariablesPage />} />
                <Route path="integrations" element={<SyntheticsIntegrationSettings />} />
                <Route path="private-locations" element={<SyntheticsPrivateLocations />} />
                <Route path="continuous-testing" element={<ContinuousTestingSettings />} />
                <Route path="mobile-applications" element={<MobileApplicationsSettings />} />
              </Route>
              <Route path="/rum" element={<RumLayout />}>
                <Route index element={<RumSummaryPage />} />
                <Route path="operations" element={<RumOperationsPage />} />
                <Route path="explorer" element={<RumExplorerPage />} />
              </Route>
              <Route path="/product-analytics" element={<ProductAnalyticsLayout />}>
                <Route index element={<ProductAnalyticsPage />} />
                {['users', 'devices', 'traffic', 'engagement', 'performance'].map((p) => (
                  <Route key={p} path={p} element={<ProductAnalyticsPage />} />
                ))}
              </Route>
              <Route path="/security" element={<SecurityLayout />}>
                <Route index element={<SecurityOverviewPage />} />
                <Route path="inbox" element={<InboxPage />} />
                <Route path="signals" element={<SignalsPage />} />
                <Route path="feed" element={<FeedPage />} />
                <Route path="settings" element={<Navigate to="/security/siem/settings" replace />} />
              </Route>
              <Route path="/security/appsec" element={<AppsecLayout />}>
                <Route index element={<AppsecOverviewPage />} />
                <Route path="signals" element={<AppsecSignalsPage />} />
                <Route path="findings" element={<ApiFindingsPage />} />
                <Route path="findings/compliance" element={<CompliancePage />} />
                <Route path="investigate" element={<SecurityTracesPage />} />
                <Route path="investigate/users" element={<AppsecUsersPage />} />
                <Route path="investigate/attackers" element={<AttackersPage />} />
                <Route path="inventory" element={<EndpointsPage />} />
                <Route path="inventory/services" element={<AppsecServicesPage />} />
                <Route path="policies" element={<InAppWafPage />} />
                <Route path="policies/business-logic" element={<BusinessLogicPage />} />
                <Route path="policies/rules" element={<AppsecRulesPage />} />
                <Route path="policies/denylist" element={<DenylistPage />} />
                <Route path="policies/passlist" element={<PasslistPage />} />
                <Route path="policies/sensitive-data" element={<SensitiveDataPage />} />
                <Route path="settings" element={<AppsecSetupPage />} />
              </Route>
              <Route path="/security/workload-protection" element={<WorkloadLayout />}>
                <Route index element={<WorkloadOverviewPage />} />
                <Route path="signals" element={<WorkloadSignalsPage />} />
                <Route path="investigate" element={<AgentEventsPage />} />
                <Route path="findings" element={<WorkloadFindingsPage />} />
                <Route path="inventory" element={<HostsContainersPage />} />
                <Route path="inventory/serverless" element={<WpServerlessPage />} />
                <Route path="inventory/coverage" element={<CoveragePage />} />
                <Route path="policies" element={<AgentConfigurationPage />} />
                <Route path="policies/detection-rules" element={<WorkloadDetectionRulesPage />} />
                <Route path="policies/finding-rules" element={<FindingRulesPage />} />
                <Route path="setup" element={<WorkloadSetupPage />} />
              </Route>
              <Route path="/security/ai-guard" element={<AiGuardLayout />}>
                <Route index element={<AiGuardInvestigatePage />} />
                <Route path="signals" element={<AiGuardSignalsPage />} />
                <Route path="discover" element={<AiGuardDiscoverPage />} />
                <Route path="playground" element={<AiGuardPlaygroundPage />} />
                <Route path="settings" element={<AiGuardSettingsPage />} />
              </Route>
              <Route path="/security/cloud" element={<CloudSecurityLayout />}>
                <Route index element={<CloudSummaryPage />} />
                <Route path="inbox" element={<CloudInboxPage />} />
                <Route path="findings" element={<MisconfigurationsPage />} />
                <Route path="vulnerabilities" element={<InfraVulnerabilitiesPage />} />
                <Route path="inventory" element={<ResourcesPage />} />
                <Route path="inventory/packages" element={<PackagesPage />} />
                <Route path="inventory/cves" element={<CveExplorerPage />} />
                <Route path="settings" element={<CloudSecuritySetupPage />} />
              </Route>
              <Route path="/security/siem" element={<SiemLayout />}>
                <Route index element={<SiemOverviewPage />} />
                <Route path="content-packs" element={<ContentPacksPage />} />
                <Route path="signals" element={<SiemSignalsPage />} />
                <Route path="rules" element={<RulesPage />} />
                <Route path="rules/:id" element={<RuleEditorPage />} />
                <Route path="settings" element={<SiemSettingsPage />} />
              </Route>
              <Route path="/rum/replay" element={<SessionReplayLayout />}>
                <Route index element={<Navigate to="sessions" replace />} />
                <Route path="sessions" element={<RecordingsPage />} />
                <Route path="playlists" element={<PlaylistsPage />} />
                <Route path="playlists/:id" element={<PlaylistPage />} />
                <Route path="heatmaps" element={<HeatmapsPage />} />
              </Route>
              <Route path="/rum/replay/sessions/:id" element={<ReplayPlayerPage />} />
              <Route path="/rum/applications" element={<RumApplicationsPage />} />
              <Route path="/rum/applications/:id" element={<RumApplicationPage />} />
              <Route path="/synthetics/create" element={<SyntheticTestEditor />} />
              <Route path="/synthetics/browser/new" element={<BrowserTestCreatePage />} />
              <Route path="/synthetics/templates" element={<ApiTemplatesPage />} />
              <Route path="/synthetics/tests/:id" element={<SyntheticTestPage />} />
              <Route path="/synthetics/tests/:id/edit" element={<SyntheticTestEditor />} />
              <Route path="/feature-flags" element={<FeatureFlagsLayout />}>
                <Route index element={<FlagsOverview />} />
                <Route path="history" element={<FlagHistoryPage />} />
              </Route>
              <Route path="/feature-flags/create" element={<CreateFlagPage />} />
              <Route path="/feature-flags/environments" element={<EnvironmentsPage />} />
              <Route path="/feature-flags/settings" element={<Navigate to="/feature-flags/environments" replace />} />
              <Route path="/feature-flags/:id" element={<FlagDetailPage />} />
              <Route path="/feature-flags/:id/edit" element={<CreateFlagPage />} />
              <Route path="/event" element={<EventsLayout />}>
                <Route index element={<Navigate to="explorer" replace />} />
                <Route path="explorer" element={<EventExplorer />} />
                <Route path="inbox" element={<TriageInbox />} />
                <Route path="summary" element={<EventsSummary />} />
              </Route>
              <Route path="/event/settings" element={<EventSettingsLayout />}>
                <Route index element={<Navigate to="correlators" replace />} />
                <Route path="projects" element={<EventProjectsPage />} />
                <Route path="correlators" element={<CorrelatorsPage />} />
                <Route path="intelligent-correlation" element={<IntelligentCorrelationPage />} />
                <Route path="attributes" element={<WorkItemAttributesPage />} />
                <Route path="maintenance-windows" element={<MaintenanceWindowsPage />} />
                <Route path="pipelines" element={<EventPipelinesPage />} />
                <Route path="generate-metrics" element={<EventGenerateMetricsPage />} />
              </Route>
              <Route path="/check/summary" element={<CheckSummary />} />
              <Route path="/watchdog" element={<WatchdogLayout />}>
                <Route index element={<WatchdogPage />} />
                <Route path="external-provider-status" element={<ExternalProviderStatus />} />
              </Route>
              <Route path="/portal" element={<PortalLayout />}>
                <Route index element={<Navigate to="/portal/home" replace />} />
                <Route path="home" element={<PortalHome />} />
                <Route path="scorecards" element={<ScorecardsPage />} />
                <Route path="surveys" element={<SurveysPage />} />
                <Route path="surveys/new" element={<SurveyEditorPage />} />
                <Route path="surveys/:id/edit" element={<SurveyEditorPage />} />
                <Route path="surveys/:id/results" element={<SurveyResultsPage />} />
                <Route path="actions" element={<ActionsPage />} />
                <Route path="actions/new" element={<ActionEditorPage />} />
                <Route path="actions/:id/edit" element={<ActionEditorPage />} />
                <Route path="actions/:id" element={<ActionRunPage />} />
                <Route path="catalog" element={<SoftwareCatalogPage />} />
                <Route path="catalog/new" element={<EntityFormPage />} />
                <Route path="catalog/edit/:id" element={<EntityFormPage />} />
                <Route path="reports" element={<ReportsLayout />}>
                  <Route index element={<Navigate to="teams" replace />} />
                  <Route path="teams" element={<TeamsPerformance />} />
                  <Route path="reliability" element={<ReliabilityOverview />} />
                  <Route path="catalog-health" element={<CatalogHealth />} />
                  <Route path="scorecards" element={<ScorecardsPerformance />} />
                </Route>
              </Route>
              <Route path="/portal/settings" element={<PortalSettings />}>
                <Route index element={<Navigate to="sources" replace />} />
                <Route path="sources" element={<SettingsSources />} />
                <Route path="configurations" element={<SettingsConfigurations />} />
                <Route path=":page" element={<PortalSettingsSoon />} />
              </Route>
              <Route path="/portal/surveys/:id/respond" element={<SurveyRespondPage />} />
              <Route path="/automation" element={<AutomationLayout />}>
                <Route index element={<WorkflowsList />} />
                <Route path="intro" element={<WorkflowsIntro />} />
                <Route path="blueprints" element={<WorkflowsBlueprints />} />
                <Route path="analytics" element={<WorkflowsAnalytics />} />
                <Route path="actions" element={<ActionCatalogPage />} />
                <Route path="apps" element={<AppsList />} />
                <Route path="apps/intro" element={<AppsIntro />} />
                <Route path="apps/blueprints" element={<AppsBlueprints />} />
                <Route path="agents" element={<AgentsPage />} />
                <Route path="agents/skills" element={<SkillsLibraryPage />} />
                <Route path="agents/new" element={<NewAgentPage />} />
                <Route path="agents/edit" element={<AgentEditorPage />} />
                <Route path="agents/runs/:id" element={<AgentRunPage />} />
                <Route path="agents/:id" element={<AgentEditorPage />} />
              </Route>
              <Route path="/automation/workflows/new" element={<NewWorkflowPage />} />
              <Route path="/automation/workflows/:id" element={<WorkflowEditorPage />} />
              <Route path="/automation/apps/new" element={<AppBuilderPage />} />
              <Route path="/automation/apps/:id/edit" element={<AppBuilderPage />} />
              <Route path="/automation/apps/:id" element={<AppViewPage />} />
              <Route path="/assist" element={<ChatPage />} />
              <Route path="/assist/c/:id" element={<ChatPage />} />
              <Route path="/assist/settings" element={<AssistSettingsPage />} />
              <Route path="/assist/reports" element={<AssistReportsPage />} />
              <Route path="/assist/investigations" element={<InvestigationLayout />}>
                <Route index element={<InvestigationList />} />
                <Route path="monitors" element={<InvestigationMonitors />} />
                <Route path="reports" element={<InvestigationReports />} />
                <Route path="new" element={<NewInvestigation />} />
                <Route path=":id" element={<InvestigationRun />} />
              </Route>
              <Route path="/assist/investigations/settings" element={<InvestigationSettingsLayout />}>
                <Route index element={<KnowledgeBasePage />} />
                <Route path="memories" element={<MemoriesPage />} />
                <Route path="notifications" element={<NotificationsPage />} />
                <Route path="rate-limits" element={<RateLimitsPage />} />
                <Route path="source-code" element={<SourceCodePage />} />
              </Route>
              <Route path="/assist/security-analyst" element={<SecurityAnalystPage />} />
              <Route path="/assist/security-analyst/:id" element={<SecurityRunPage />} />
              <Route path="/assist/code" element={<CodeLayout />}>
                <Route index element={<CodeSessions />} />
                <Route path="automations" element={<CodeAutomations />} />
                <Route path="usage" element={<CodeUsagePage />} />
                <Route path="settings" element={<CodeSettingsLayout />}>
                  <Route index element={<CodeAdminSettings />} />
                  <Route path="repositories" element={<CodeRepositories />} />
                </Route>
              </Route>
              <Route path="/assist/code/sessions/:id" element={<CodeSessionPage />} />
              <Route path="/assist/credits" element={<CreditsPage />} />
              <Route path="/assist/usage" element={<UsagePage />} />
              <Route path="/incidents" element={<IncidentsPage />} />
              <Route path="/incidents/:id" element={<IncidentPage />} />
              <Route path="/on-call" element={<OnCallLayout />}>
                <Route index element={<OnCallSummaryPage />} />
                <Route path="teams" element={<OnCallTeamsPage />} />
                <Route path="pages/:id?" element={<OnCallPagesPage />} />
                <Route path="schedules" element={<OnCallSchedulesPage />} />
                <Route path="escalation-policies/:id?" element={<OnCallPoliciesPage />} />
                <Route path="analytics" element={<OnCallAnalyticsPage />} />
                <Route path="profile" element={<OnCallProfilePage />} />
              </Route>
              <Route path="/on-call/schedules/new" element={<OnCallScheduleEditor />} />
              <Route path="/on-call/schedules/:id" element={<OnCallScheduleEditor />} />
              <Route path="/status-pages" element={<StatusPagesPage />} />
              <Route path="/status-pages/new" element={<StatusPageEditorPage />} />
              <Route path="/status-pages/:id" element={<StatusPagePage />} />
              <Route path="/status-pages/:id/edit" element={<StatusPageEditorPage />} />
              <Route path="/account/profile" element={<PersonalSettings />} />
              <Route path="/teams" element={<TeamsPage />} />
              <Route path="/metrics" element={<MetricsLayout />}>
                <Route index element={<MetricsExplorer />} />
                <Route path="overview" element={<MetricsOverview />} />
                <Route path="catalog" element={<MetricsCatalog />} />
                <Route path="summary" element={<Navigate to="/metrics/catalog" replace />} />
                <Route path="volume" element={<Navigate to="/metrics/catalog" replace />} />
                <Route path="derived" element={<DerivedMetrics />} />
              </Route>
              <Route path="/metrics/settings" element={<MetricsSettingsLayout />}>
                <Route index element={<Navigate to="rules" replace />} />
                <Route path="rules" element={<MetricRulesPage />} />
                <Route path="filtered" element={<FilteredMetricsPage />} />
              </Route>
              <Route path="/instance/orgs" element={<InstanceOrgsPage />} />
              <Route path="/sensitive-data-scanner" element={<Navigate to="/sensitive-data-scanner/findings" replace />} />
              <Route path="/sensitive-data-scanner/findings" element={<SensitiveDataFindingsPage />} />
              <Route path="/organization-settings" element={<OrgSettingsLayout />}>
                <Route index element={<Navigate to="users" replace />} />
                <Route path="users" element={<UsersPage />} />
                <Route path="api-keys" element={<ApiKeysPage />} />
                <Route path="data-retention" element={<DataRetentionPage />} />
                <Route path="saml-mappings" element={<SamlMappingsPage />} />
                <Route path="roles" element={<RolesPage />} />
                <Route path="login-methods" element={<LoginMethodsPage />} />
                <Route path="audit-trail" element={<AuditTrailPage />} />
                <Route path="assist" element={<AssistProviderPage />} />
                <Route path="sensitive-data-scanner" element={<SensitiveDataScannerPage />} />
                <Route path="*" element={<OrgComingSoon />} />
              </Route>
              <Route path="*" element={<ComingSoon />} />
            </Routes>
          </Suspense>
        </main>
      </div>
    </TimeProvider>
  );
}

export function App() {
  return (
    <Suspense fallback={<Loading />}>
      <Routes>
        <Route path="/login" element={<LoginPage />} />
        <Route path="/login/link/:token" element={<LinkPage />} />
        {/* Read-only status pages: no sign-in for public ones (the API decides what a visitor may see). */}
        <Route path="/status/:slug" element={<PublicStatusPage />} />
        <Route
          path="*"
          element={
            <AuthGate>
              <Shell />
            </AuthGate>
          }
        />
      </Routes>
    </Suspense>
  );
}
