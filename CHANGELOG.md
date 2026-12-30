# Changelog

## [0.32.3](https://github.com/observecraft/observecraft/compare/v0.32.2...v0.32.3) (2026-12-30)


### Bug fixes

* close findings of deleted files and drop replaced cost rows ([ac67d08](https://github.com/observecraft/observecraft/commit/ac67d08a2f73c2fbd99d3d58da1a2a57afe4575d))

## [0.32.2](https://github.com/observecraft/observecraft/compare/v0.32.1...v0.32.2) (2026-12-30)


### Bug fixes

* let metrics catch up, deliver library telemetry and tidy monitor emails ([cf66204](https://github.com/observecraft/observecraft/commit/cf66204de5ceb1e48fc7b29a6c64b05175696a46))

## [0.32.1](https://github.com/observecraft/observecraft/compare/v0.32.0...v0.32.1) (2026-12-29)


### Bug fixes

* keep metrics ingestion, rollups and heavy pages working on a busy install ([4ac64fe](https://github.com/observecraft/observecraft/commit/4ac64fea5b911d784bbd3251ab2f0164a6615331))


### Dependencies

* bump googleapis/release-please-action ([ff6ea23](https://github.com/observecraft/observecraft/commit/ff6ea23c8b9591b7c0f1ffa48dc2681b6727679a))

## [0.32.0](https://github.com/observecraft/observecraft/compare/v0.31.3...v0.32.0) (2026-12-28)


### Features

* **vanta:** send only what runs in production, and speed up Code Security ([63f37be](https://github.com/observecraft/observecraft/commit/63f37be429c7824bc3e736b5119296d29fc72129))

## [0.31.3](https://github.com/observecraft/observecraft/compare/v0.31.2...v0.31.3) (2026-12-23)


### Bug fixes

* **connectors:** send a User-Agent with the token exchange login request ([aad74be](https://github.com/observecraft/observecraft/commit/aad74be8e33300f7e261f64159377cc8d6bf2126)), refs [#213](https://github.com/observecraft/observecraft/issues/213)


### Dependencies

* bump the actions group across 1 directory with 6 updates ([549741f](https://github.com/observecraft/observecraft/commit/549741fccf2515213ff4e597a3f6b062b21dae23))
* bump the actions group with 5 updates ([30691a4](https://github.com/observecraft/observecraft/commit/30691a4bbfa4d49b221bacfcb6e37ad0189ac4ce))

## [0.31.2](https://github.com/observecraft/observecraft/compare/v0.31.1...v0.31.2) (2026-12-16)


### Bug fixes

* **appsec:** count security traces per day without aggregating in a lambda ([377827f](https://github.com/observecraft/observecraft/commit/377827f942be7fe430fad83555138dbc5457527c))
* **assist:** offer the monitor status the search accepts (nodata) ([080de01](https://github.com/observecraft/observecraft/commit/080de0142a336d821538dd916725d2c90add7c1b))
* **logs:** write the server's and intake's logs without colors outside a terminal ([a322da2](https://github.com/observecraft/observecraft/commit/a322da2bdf5359cfcbd24ef625a0211cf44a1207))
* **metrics:** re-roll late buckets an hour per query ([59eab49](https://github.com/observecraft/observecraft/commit/59eab49537ef534310d668916fb578553a2c74fa))
* **profiles:** store uploaded profiles in the otel database ([8c066fc](https://github.com/observecraft/observecraft/commit/8c066fc69cad94782882b8d085ef424217506f22))
* **self-monitoring:** count logs in usage and report Kafka lag with partitions not stored yet ([1a89509](https://github.com/observecraft/observecraft/commit/1a8950971326c4ba843323128a89ba22cc456b48))


### Performance

* **cloud-security:** count, group and explore vulnerabilities in the database ([d96d61e](https://github.com/observecraft/observecraft/commit/d96d61e1d015ada215b9ecc811663339108dbb73))
* **fleet:** read the agents' settings, not their whole inventory ([8d5dd81](https://github.com/observecraft/observecraft/commit/8d5dd8156bc91ce25b3114855f0ecaef8b4736c9))
* **helm:** tune the bundled and operator Postgres ([77a0ed0](https://github.com/observecraft/observecraft/commit/77a0ed0d99b52617469844f68cddce64f42583c9))
* **llm:** find LLM spans through the attribute key index and read every facet in one scan ([f0fbd3f](https://github.com/observecraft/observecraft/commit/f0fbd3f8ceb76a5db257da7ff6cd21992dd40b4c))
* **web:** load pages with their route and cache built assets for good ([1dc3ecb](https://github.com/observecraft/observecraft/commit/1dc3ecb3368ea61f9eed2bb720867724f856bffa))


### Documentation

* keep environment and host names out of commit messages ([52dbe48](https://github.com/observecraft/observecraft/commit/52dbe48c8ad1973ae003af1a6f1fd564b2ca8520))

## [0.31.1](https://github.com/observecraft/observecraft/compare/v0.31.0...v0.31.1) (2026-12-11)


### Bug fixes

* **code-security:** close GitLab vulnerabilities its default branch no longer has ([6ebbb86](https://github.com/observecraft/observecraft/commit/6ebbb8658bf64f2656fd1b71d5cc75fad8ecf079))
* **metrics:** re-roll late buckets in place instead of rewinding the rollups ([dc7929f](https://github.com/observecraft/observecraft/commit/dc7929fee9e972a094263224e8e7d6156ddb5458))

## [0.31.0](https://github.com/observecraft/observecraft/compare/v0.30.0...v0.31.0) (2026-12-09)


### Features

* **status-pages:** components follow monitors, with history filled from their data ([3e0f02c](https://github.com/observecraft/observecraft/commit/3e0f02cfff12006cf9c0fe17c49b0715433b6f6c))
* **status-pages:** link monitors to components in the editor and show their history ([03c6531](https://github.com/observecraft/observecraft/commit/03c6531ca101c832d589b56170295d00dff36713))
* **status-pages:** monitors linked to components declare incidents ([fa94c29](https://github.com/observecraft/observecraft/commit/fa94c2981c8271c569d0f68adbca34b10cb3f7b5))


### Bug fixes

* **kubernetes:** read the Datadog Agent's events without a ? in the query ([25de718](https://github.com/observecraft/observecraft/commit/25de7185856f0eec848977ad0d402162b65cd643))
* **kubernetes:** show the Datadog Agent's Kubernetes events in the resource panel ([fa94eaf](https://github.com/observecraft/observecraft/commit/fa94eafbec089dd03ee3bb5516810fe8296946bc))
* **logs:** give logs their Datadog Agent host's tags, as Datadog does ([a9e6928](https://github.com/observecraft/observecraft/commit/a9e6928c5c7499d94831a68826d28c395faafe17))
* **logs:** show the facets of a busy org while the explorer is live ([7b918fc](https://github.com/observecraft/observecraft/commit/7b918fc8010fbab3a3c3d4d9103031c73ebc4bc4))


### Dependencies

* bump the actions group across 1 directory with 8 updates ([31751c3](https://github.com/observecraft/observecraft/commit/31751c3e87be1de84be14393a77198d4fbd1b8af))

## [0.30.0](https://github.com/observecraft/observecraft/compare/v0.29.0...v0.30.0) (2026-12-04)


### Features

* **vanta:** send security signals as security tasks, created by the install's sender address ([baa4b03](https://github.com/observecraft/observecraft/commit/baa4b03156594d347746e0a54984faf97015f9b3))


### Bug fixes

* **ci:** rebuild the image's runtime stage without the layer cache so apt-get upgrade picks up security fixes ([97fd266](https://github.com/observecraft/observecraft/commit/97fd266f915118bff61e45566024444eaad5dc9a))
* **cloud-security:** name container images by repository and tag when the Agent sends bare tags ([601e2fb](https://github.com/observecraft/observecraft/commit/601e2fb868d6120c6429d82944d51879e056c97f))
* **helm:** expire ClickHouse's system logs and keep text_log at information level ([0008861](https://github.com/observecraft/observecraft/commit/00088615985253ea89cae499dc30d4a85c33dd0f))
* **infrastructure:** store resource changes' detection time as a timestamp, not epoch milliseconds ([c8fa0fb](https://github.com/observecraft/observecraft/commit/c8fa0fb0d0a65eaaf719c4153c63bc3446216158))
* **integrations:** open the Vanta tile's own page instead of installing it ([9951e39](https://github.com/observecraft/observecraft/commit/9951e398347f45d93246623de11f2b3766b0ad74))
* **metrics:** re-roll late samples up to six days and skip older ones instead of halting rollups ([54f4e6a](https://github.com/observecraft/observecraft/commit/54f4e6ab5e6228ace778178ac9327d9b2c8d69bf))
* **vanta:** send the log index daily limit as int32 millions of events, a type Vanta accepts ([3c2a0f4](https://github.com/observecraft/observecraft/commit/3c2a0f49267c0d94c5ca781dd201a9d374e88fca))


### Documentation

* lead the README with Datadog compatibility, the website and a two-minute try ([e72f121](https://github.com/observecraft/observecraft/commit/e72f121b5ef709c139c525450cbdad55eed0ceb3))
* show the log ingestion benchmark against ClickStack and VictoriaLogs in the README ([a69555f](https://github.com/observecraft/observecraft/commit/a69555f40bee729d24a027178bc95411f223e6ca))

## [0.29.0](https://github.com/observecraft/observecraft/compare/v0.28.0...v0.29.0) (2026-11-27)


### Features

* **vanta:** send the organization's members to Vanta as compliance evidence ([06a85dc](https://github.com/observecraft/observecraft/commit/06a85dc5a290f4d323801dbce72eb659fdf6105b))
* **vanta:** send vulnerabilities, security findings, monitors, detection rules and log indexes ([104496b](https://github.com/observecraft/observecraft/commit/104496bccad58f11dd3992f01a8ed36c3e259e74))


### Bug fixes

* **mcp:** give 2026-07-28 tools/list results ttlMs and cacheScope ([3af15da](https://github.com/observecraft/observecraft/commit/3af15da51885467a5f7e92dcc2bdaceaaaba8b8e))

## [0.28.0](https://github.com/observecraft/observecraft/compare/v0.27.2...v0.28.0) (2026-11-26)


### Features

* **slack:** /observecraft and Slack events, acting as the member with the Slack user's email ([68e22f7](https://github.com/observecraft/observecraft/commit/68e22f7ee1b0206bfcce3873440dfc8f057a1e10))


### Bug fixes

* **slack:** check Slack's signature before reading a request's body ([34e8100](https://github.com/observecraft/observecraft/commit/34e8100cf4228038c00fd2b67e4c7a2c31e237fc))


### Dependencies

* bump the cargo group in /server with 6 updates ([a7dceb9](https://github.com/observecraft/observecraft/commit/a7dceb91f5a9bc17058a5f418ef304e77b10da8d))
* bump the npm group in /web with 5 updates ([1728b1d](https://github.com/observecraft/observecraft/commit/1728b1d9856be8a40e3ddf9c3d8fc9c9ef72d5d9))

## [0.27.2](https://github.com/observecraft/observecraft/compare/v0.27.1...v0.27.2) (2026-11-24)


### Bug fixes

* **rum:** play Session Replay recordings in the browser SDK's change format ([c6c4b7a](https://github.com/observecraft/observecraft/commit/c6c4b7a466ebfbee4f523d891b54ad329dbb9294))

## [0.27.1](https://github.com/observecraft/observecraft/compare/v0.27.0...v0.27.1) (2026-11-20)


### Bug fixes

* **intake:** Session Replay segments sent through the SDK's proxy option are stored ([a845159](https://github.com/observecraft/observecraft/commit/a845159e64d3171f0a4bfeff863a2213c6aa4220))
* **remediation:** say the connection's token can't see a repository instead of a wrong URL ([0896d94](https://github.com/observecraft/observecraft/commit/0896d940ef2b5acd8a8f9cb6cdd550ffc46bbd1c))


### Performance

* **gitlab:** poll pipelines every 5 minutes and import vulnerabilities every 6 hours ([8d87554](https://github.com/observecraft/observecraft/commit/8d87554e4b7200eb4d8e0a85343dce245e3fbad0))

## [0.27.0](https://github.com/observecraft/observecraft/compare/v0.26.0...v0.27.0) (2026-11-18)


### Features

* **cloud-cost:** service logos on the cost map, a color of its own for new spend ([bd573e6](https://github.com/observecraft/observecraft/commit/bd573e6e5d564ef2bbea3aeca39dc1f864eb0519))
* **dashboards:** search suggestions and author/team/favorites/widgets.title filters ([78e1062](https://github.com/observecraft/observecraft/commit/78e10623f01fbd6cd32f9bdc49dcb2eb0472e469))


### Bug fixes

* **intake:** RUM client tokens read the org's ingest limits ([048fdfe](https://github.com/observecraft/observecraft/commit/048fdfe476d9774681d9d2f569b0f4af147093d6))
* **monitors:** readable group labels on the status timeline, query box sized to its query ([98e3e6b](https://github.com/observecraft/observecraft/commit/98e3e6bdfcf56e732116191f7568813d0cbcc62d))


### Performance

* **dashboards:** draw panels as their queries complete and gzip the live stream ([881b7ee](https://github.com/observecraft/observecraft/commit/881b7ee4357dc2b96f25ae701048c294e0870975))


### Dependencies

* bump rust in /server in the docker group ([8410006](https://github.com/observecraft/observecraft/commit/84100062fd498764591c18d7198c05fb9c6151a2))
* bump the actions group across 1 directory with 8 updates ([75d0fab](https://github.com/observecraft/observecraft/commit/75d0fab3e27e2aaf7feced86bfbc7dff1acc4100))
* bump the cargo group across 1 directory with 8 updates ([0a7d199](https://github.com/observecraft/observecraft/commit/0a7d1998675360bef80b16809fc0253ce9c1ccd9))
* bump the npm group across 1 directory with 7 updates ([a891f0e](https://github.com/observecraft/observecraft/commit/a891f0ec90da234b9fbd1552690cd7f060247a66))

## [0.26.0](https://github.com/observecraft/observecraft/compare/v0.25.0...v0.26.0) (2026-11-16)


### Features

* **notifications:** HTML emails with the logo, state band, graph and working buttons ([f1241b3](https://github.com/observecraft/observecraft/commit/f1241b3c0ed5c0e1996accbc4773a3b8df2ecafd))
* **web:** confirm a mute and open Personal Settings sections from email links ([b98241c](https://github.com/observecraft/observecraft/commit/b98241ce523ac75e8106d046c9149a6535e78ea8))


### Documentation

* describe ObserveCraft's emails ([ff4f39e](https://github.com/observecraft/observecraft/commit/ff4f39e20f94f5de10e28f18e0f1d3a50fe8de49))

## [0.25.0](https://github.com/observecraft/observecraft/compare/v0.24.0...v0.25.0) (2026-11-16)


### Features

* **api:** MCP server for AI agents ([a8e426e](https://github.com/observecraft/observecraft/commit/a8e426eb8328c4a559ab9d25c6903840b78b6426))
* **web:** show the MCP server endpoint and client setup with application keys ([1e12e33](https://github.com/observecraft/observecraft/commit/1e12e333412edc837a95a64d19bee465decc1d0a))


### Documentation

* **adr:** ADR-0009, an MCP server for AI agents on the API server ([2898846](https://github.com/observecraft/observecraft/commit/28988462f885b650cf024800b0a2b01e8119c5da))
* document the MCP server ([b60baf2](https://github.com/observecraft/observecraft/commit/b60baf2fc84378bc900e5e82694e6ee0f7408899))

## [0.24.0](https://github.com/observecraft/observecraft/compare/v0.23.0...v0.24.0) (2026-11-15)


### Features

* **cloud-security:** name AWS accounts by their alias ([e69a6c5](https://github.com/observecraft/observecraft/commit/e69a6c5cf0bc995ee28a8038b8c9df988c653d8e))


### Bug fixes

* **apm:** disk charts of the service page fall back to what OpenTelemetry hosts send ([11ecda6](https://github.com/observecraft/observecraft/commit/11ecda6db141009ecb8cfea21458bdf409dc4f3b))
* **cloud-security:** title vulnerabilities by their advisory, not its OSV id ([84f48e4](https://github.com/observecraft/observecraft/commit/84f48e46b34918ad11f8411eed7bd706b88548d9))
* **logs:** a decimal Datadog trace id no longer hides the hex one next to it ([31d2611](https://github.com/observecraft/observecraft/commit/31d2611b58a9da275f1650dc60f5c4238c1ca0b3))
* **monitors:** evaluate a group once its data covers the window (require_full_window) ([681c9ce](https://github.com/observecraft/observecraft/commit/681c9ce29dad20c0d64f6fd4606cf2c3998423c0))
* **security:** overview cards wait for their product's summary and count every misconfiguration source ([4734051](https://github.com/observecraft/observecraft/commit/4734051ce87a058bd6562c8c938197091ad95e40))
* **tagging:** leave provider-managed Kubernetes objects out and evaluate the crawlers' cloud resources ([c0d17b8](https://github.com/observecraft/observecraft/commit/c0d17b8109981bc94433f2b16b6a5d60f861a530))


### Performance

* **security:** precompute vulnerability matches and count Cloud Security in the database ([b47afb1](https://github.com/observecraft/observecraft/commit/b47afb191ec32bb152a309753fff89d3c52b9774))

## [0.23.0](https://github.com/observecraft/observecraft/compare/v0.22.0...v0.23.0) (2026-11-14)


### Features

* **cloud-security:** list every connected cloud account with its name and logo ([da138f6](https://github.com/observecraft/observecraft/commit/da138f675f823515bf3d3f4a0f8d752b4e3303ba))
* **code-security:** fix with Assist: explain findings and fix them in code (ADR-0008 levels 1 and 2) ([382b3fc](https://github.com/observecraft/observecraft/commit/382b3fcfad3037c0a701ee3429661a28c7307b5d))
* **code-security:** import GitLab's scanners' results ([329a725](https://github.com/observecraft/observecraft/commit/329a7256eaf1c392d859d655b0d463da6ef04759))
* **code-security:** show GitLab's findings, repository logos and links ([f649315](https://github.com/observecraft/observecraft/commit/f64931581c50c0e90f2c53c913b6335bc50036e9))
* **logs:** Datadog-compatible Sensitive Data Scanner API ([68475d5](https://github.com/observecraft/observecraft/commit/68475d58620798fad59ef382750b101a9a23bafe))
* **logs:** Sensitive Data Scanner API for the UI ([9aa0761](https://github.com/observecraft/observecraft/commit/9aa0761b07a341119cc955c71980abc83e17014a))
* **logs:** Sensitive Data Scanner engine in the log indexer and live tail ([20f7550](https://github.com/observecraft/observecraft/commit/20f7550bfaaca493ef7474d8af1875bc1b2605fb))
* **logs:** Sensitive Data Scanner settings and findings pages ([b984709](https://github.com/observecraft/observecraft/commit/b9847098a8dbc4420085cbc67699d76be672acf9))
* **security:** fix in infrastructure and add tags with Assist (ADR-0008 level 3) ([c41855b](https://github.com/observecraft/observecraft/commit/c41855be2d46deaca1fcd996818f4162b5e59904))
* **security:** overview shows Cloud Security, Workload Protection and AI Guard ([26b4d66](https://github.com/observecraft/observecraft/commit/26b4d663ee9e647b92b3ad3d4a4a8e489fb1cd17))
* **security:** service, distribution, ecosystem and cloud resource icons ([1ded451](https://github.com/observecraft/observecraft/commit/1ded4515c58731cdf65bc275607aaf1bd5102dcc))
* **security:** setup pages for App & API Protection, Cloud Security and Workload Protection ([e30ea6a](https://github.com/observecraft/observecraft/commit/e30ea6a27292ece13e3a455266da2ee7efb76a77))
* **tagging:** resource provenance, tagging policies and their coverage (ADR-0008) ([8a78ded](https://github.com/observecraft/observecraft/commit/8a78ded6d96233829b52c96a4e6edd00472794d4))
* **tagging:** Tag Coverage page, policy editor with snippets and Source columns ([706a241](https://github.com/observecraft/observecraft/commit/706a241590a3445ac94fecc0ab7b661d8e700673))


### Bug fixes

* **ci:** tf-compat waits for its lanes only, and keeps org-wide lists in one lane ([c808303](https://github.com/observecraft/observecraft/commit/c8083033414c5ebed89c8cb56ffcce0c99e8472b))
* **cloud-security:** host coverage counts listed hosts that sent an SBOM ([65ffac8](https://github.com/observecraft/observecraft/commit/65ffac8f446ee003557c8789d2da1895365aaf27))
* **cloud-security:** match host and image packages to distribution advisories ([5d83a10](https://github.com/observecraft/observecraft/commit/5d83a103570ba025b4e0dda948497e5dbc1bef8d))
* **code-security:** OSV advisories of OS distributions keep their release ([9063bb9](https://github.com/observecraft/observecraft/commit/9063bb9ac4e380f153e5a0b229f6fe3aee270429))
* **logs:** the rule tester hashes with the org's key, as the indexer does ([2f40bf4](https://github.com/observecraft/observecraft/commit/2f40bf46b670b68660762b5fd6d7398b59b4afe6))
* **security:** align the attributes the S3 public access fix writes as terraform fmt does ([61c6ecb](https://github.com/observecraft/observecraft/commit/61c6ecb53a69d78ee57891333d5896e8b51615f8))
* **tagging:** readable resource types and accounts in the provenance and tag coverage tables ([d82c8dd](https://github.com/observecraft/observecraft/commit/d82c8dd2691916e1c9135ecab3bc8f365bbe1815))
* **workload-protection:** readable Signal Trends axis, no horizontal overflow ([e7fbd23](https://github.com/observecraft/observecraft/commit/e7fbd2314832a2147bd49433898f237d93120dba))


### Documentation

* **adr:** fix findings where they come from: provenance, tagging policies and Assist fixes ([08cd489](https://github.com/observecraft/observecraft/commit/08cd489f69bf4ab68063dfe746b741e66abccc53))
* Sensitive Data Scanner ([7c90c4a](https://github.com/observecraft/observecraft/commit/7c90c4ae137041ee150f1cb14e33312259116203))

## [0.22.0](https://github.com/observecraft/observecraft/compare/v0.21.3...v0.22.0) (2026-11-13)


### Features

* **apm:** filter the service page by its primary tags (cluster, namespace) ([10c92d0](https://github.com/observecraft/observecraft/commit/10c92d05d3a6315c498429089caea3e52f6a38e7))
* **apm:** label the dependency map with rates and errors, add node cards ([de045a7](https://github.com/observecraft/observecraft/commit/de045a7fb9b471053cca320716521779c709be93))
* **apm:** mark deployments on the service latency chart, totals on its charts ([0d353ae](https://github.com/observecraft/observecraft/commit/0d353aede5dfcbf2182fa98e363104418e12dd08))
* **apm:** show a service's Kubernetes pods in its Infrastructure section ([44dcb59](https://github.com/observecraft/observecraft/commit/44dcb596f9ddc4759516b212e5c572c655a9da13))
* **apm:** show each env's requests per second in the service page's env selector ([b5d849a](https://github.com/observecraft/observecraft/commit/b5d849a61d8c75e350d403ae9183a2f703608a91))
* **apm:** show each resource's monitors in the service page's Resources table ([3f3dc77](https://github.com/observecraft/observecraft/commit/3f3dc77378e915794cb5a27a6f28b2b11a3e87b5))
* **apm:** split the service page's monitor bar by monitor status ([7161fe7](https://github.com/observecraft/observecraft/commit/7161fe7ba1144531fb9fa2d1ad667d6bfe2c77ca))


### Bug fixes

* **apm:** service page Traces show the selected operation's spans, sampled over the range ([183fc85](https://github.com/observecraft/observecraft/commit/183fc8527cfaaea3eba31a8b41ace8afeefdceb4))
* **apm:** the Resources Top 5 charts follow the selected operation ([c9c0dac](https://github.com/observecraft/observecraft/commit/c9c0dac27a4c4f1ae9b92577032d7f1dc5c6611e))
* **intake:** keep the Datadog Agent's device as a device tag ([5f9f2fc](https://github.com/observecraft/observecraft/commit/5f9f2fc7027f23b4b778381eda1771a9f48fe252))
* **monitors:** drop groups that stopped reporting a day ago; on_missing_data resolve ([#142](https://github.com/observecraft/observecraft/issues/142)) ([5ff2d9d](https://github.com/observecraft/observecraft/commit/5ff2d9d185a7d9c8bc660ac2772ac5b7eee9769f))

## [0.21.3](https://github.com/observecraft/observecraft/compare/v0.21.2...v0.21.3) (2026-11-12)


### Bug fixes

* **cloud-cost:** tag the bills' AI, networking and storage costs ([#140](https://github.com/observecraft/observecraft/issues/140)) ([1a200ae](https://github.com/observecraft/observecraft/commit/1a200ae0c85c7d2aaa9f85ff68cd9a2aabc7c2f1))

## [0.21.2](https://github.com/observecraft/observecraft/compare/v0.21.1...v0.21.2) (2026-11-11)


### Bug fixes

* **helm:** run ClickHouse with a read-only root filesystem ([#137](https://github.com/observecraft/observecraft/issues/137)) ([0869a62](https://github.com/observecraft/observecraft/commit/0869a6284cac94858cb38ef575d978e262e1e439))
* **store:** connect to Postgres over TLS (sslmode=require), for managed Postgres ([#138](https://github.com/observecraft/observecraft/issues/138)) ([14c7d98](https://github.com/observecraft/observecraft/commit/14c7d98acd19b00c45244bfd211686b12f9d3442))

## [0.21.1](https://github.com/observecraft/observecraft/compare/v0.21.0...v0.21.1) (2026-11-11)


### Bug fixes

* **cloud-cost:** read Azure exports that put each run under a time folder ([#134](https://github.com/observecraft/observecraft/issues/134)) ([7a2fa9a](https://github.com/observecraft/observecraft/commit/7a2fa9ace2f0c685b22e3711baf0a3bd1806b5ef))

## [0.21.0](https://github.com/observecraft/observecraft/compare/v0.20.0...v0.21.0) (2026-11-10)


### Features

* **integrations:** Datadog-parity integrations and a modular connector framework ([#132](https://github.com/observecraft/observecraft/issues/132)) ([5e0d343](https://github.com/observecraft/observecraft/commit/5e0d34371fb83d81f23a06a8e2a5b89cf9233093))
* **synthetics:** browser tests and AI Testing ([#122](https://github.com/observecraft/observecraft/issues/122)) ([014bd3b](https://github.com/observecraft/observecraft/commit/014bd3b7f6b9695333dc8361d9f7aa64253175c2))

## [0.20.0](https://github.com/observecraft/observecraft/compare/v0.19.0...v0.20.0) (2026-11-09)


### Features

* **integrations:** show whether an installed integration receives data and its Agent check status ([0367495](https://github.com/observecraft/observecraft/commit/03674959d0f2ec786fc8413f065b57fdfb96645f))


### Bug fixes

* **dashboards:** monitor summary widgets show only the monitors their query matches ([4a644bf](https://github.com/observecraft/observecraft/commit/4a644bf7af858e957f90b0b61d37c9f59bdd418f))
* **dashboards:** table widgets whose queries name the metric and filter render instead of crashing the dashboard ([9d59362](https://github.com/observecraft/observecraft/commit/9d5936265497fe7bd2614381e66fd7bcfacbca18))
* **integrations:** integrations set up on their own page show as installed ([ffac62f](https://github.com/observecraft/observecraft/commit/ffac62f942328637862cee5cd039e0271419a497))
* **metrics:** tag values match regardless of case, as in Datadog ([81ef176](https://github.com/observecraft/observecraft/commit/81ef17607ab343a3073483bdb68b09ead8adb586))

## [0.19.0](https://github.com/observecraft/observecraft/compare/v0.18.0...v0.19.0) (2026-11-09)


### Features

* **self-monitoring:** ObserveCraft Overview dashboard, recommended monitors and heartbeat ([0f249b2](https://github.com/observecraft/observecraft/commit/0f249b2459d820ed88e5f289398d777ddb29fab9))


### Bug fixes

* **cloud-cost:** read bills with DuckDB's JSON functions built in ([088447f](https://github.com/observecraft/observecraft/commit/088447fa8f44e812d81cb634d9f98af250463fff))
* **integrations:** give integration_installs the columns the server reads ([b924827](https://github.com/observecraft/observecraft/commit/b9248272f698e16c2260da19d29ea4576460fa41))

## [0.18.0](https://github.com/observecraft/observecraft/compare/v0.17.0...v0.18.0) (2026-11-08)


### Features

* **infrastructure:** the host panel's traces, profiles, network, changes, security and relationships ([e679962](https://github.com/observecraft/observecraft/commit/e679962c9b1bdbd308bac4cbcb2dd3f88ae1fd4c))
* **integrations:** a source's first logs install its pipeline and log-only dashboards ([536701b](https://github.com/observecraft/observecraft/commit/536701b75a7ad93ce591b88c044d69902dd810c4))
* **logs:** key-value (logfmt) pipeline in the library; no empty attributes panel ([#114](https://github.com/observecraft/observecraft/issues/114)) ([5726797](https://github.com/observecraft/observecraft/commit/5726797d2ddbc95f6bf253e037984da0f1748fc8))
* **security:** Cloud SIEM content pack for Datadog Supply Chain Firewall ([ed16a89](https://github.com/observecraft/observecraft/commit/ed16a890e918036352a991d005dab763f2a73b95))
* **security:** scan cloud accounts with Prowler; logos in Cloud Cost pickers and dashboard search ([#96](https://github.com/observecraft/observecraft/issues/96)) ([d467398](https://github.com/observecraft/observecraft/commit/d467398e21dd052e32d787d5017f2bcff64643c6))
* **ui:** Kubernetes logo and the Kubernetes project's icons for its resource kinds ([f2aea76](https://github.com/observecraft/observecraft/commit/f2aea76839b84b155d11ba995c1017faf67cf7e3))


### Bug fixes

* **infrastructure:** an EKS host's pods and containers, found by the Agent's host names ([d1ee160](https://github.com/observecraft/observecraft/commit/d1ee1609fe7e38f0b2de7e41ad40f00b62a0c86d))
* **infrastructure:** host memory charts read the Datadog Agent's system.mem metrics ([6d01138](https://github.com/observecraft/observecraft/commit/6d01138886c31fa60edb694d06890060cde76435))
* **infrastructure:** no backslash-escaped quotes in the host panel's queries ([5d45886](https://github.com/observecraft/observecraft/commit/5d45886120b394e2794b852773892e2424203df6))
* **integrations:** NetBird's connection test accepts a service user's token ([761756d](https://github.com/observecraft/observecraft/commit/761756d2cb22362c4598703edbedcc80f657774f))
* **ui:** strip the Kubernetes icons' comments without a regex ([ae75f2a](https://github.com/observecraft/observecraft/commit/ae75f2a849ad8ce67ff4cf11eddb310e0f36ad71))
* **ui:** syntax highlighting for the YAML and JSON pages show ([5f7991c](https://github.com/observecraft/observecraft/commit/5f7991c5a0b5d61d860f78444a5e791a368bef60))


### Documentation

* where the Kubernetes kind icons come from ([5cbccf0](https://github.com/observecraft/observecraft/commit/5cbccf0f48dad14ecc632f2bcff5be403b6392b8))

## [0.17.0](https://github.com/observecraft/observecraft/compare/v0.16.0...v0.17.0) (2026-11-07)


### Features

* **ci:** GitLab CI can follow every project the token sees ([b3458c2](https://github.com/observecraft/observecraft/commit/b3458c22a7de022c22d4f66effda10ce9687fcae))
* **integrations:** FleetDM hosts, policies and activities ([c2ee55f](https://github.com/observecraft/observecraft/commit/c2ee55f5bffeebe5180481ea9d644336a0fd59cc))
* **integrations:** NetBird peers and audit events ([590e46f](https://github.com/observecraft/observecraft/commit/590e46f5d25eaab9c01518c4a48844dd81d13759))


### Bug fixes

* **infrastructure:** Azure (and AKS) hosts are recognized from the Agent's cloud resource id ([b157c5e](https://github.com/observecraft/observecraft/commit/b157c5e350c733f1af771ffc8cc28db723a90d95))


### Performance

* **integrations:** load the catalog once and filter searches in the browser ([aad3583](https://github.com/observecraft/observecraft/commit/aad35832bcf7cca3a94046a3c4f16dac6d1a2007))

## [0.16.0](https://github.com/observecraft/observecraft/compare/v0.15.0...v0.16.0) (2026-11-06)


### Features

* **agent:** join stack traces into one log where logs are collected ([f796b4c](https://github.com/observecraft/observecraft/commit/f796b4cbdb2728aa6f53cca52b5ab6781042f01b))
* **dashboards:** a logo tag shows an API dashboard with an integration's logo ([f6a2122](https://github.com/observecraft/observecraft/commit/f6a2122c4de49860229113bd813fecda4b4d0616))
* **integrations:** Slack app for monitor notifications; Datadog-accurate AWS WAF, CloudFront, ECS and RDS ([#93](https://github.com/observecraft/observecraft/issues/93)) ([ce7b32d](https://github.com/observecraft/observecraft/commit/ce7b32d1fa40dcbbf5ee8bff49ee96f68ee13701))
* **logs:** read joined stack traces into error attributes and show them ([7178bdc](https://github.com/observecraft/observecraft/commit/7178bdc24c70db5465325497162f57cc9c816c7d))
* **web:** dark theme ([9072077](https://github.com/observecraft/observecraft/commit/9072077bba9a5790bac4e0dd08bad23f5f015034))


### Bug fixes

* **dashboards:** images keep Datadog's sizing ([7e9e3a3](https://github.com/observecraft/observecraft/commit/7e9e3a388822f6823ba42256dc392725a3f99fa8))
* **metrics:** a rollup after a query's group-by belongs to the query ([f824bb7](https://github.com/observecraft/observecraft/commit/f824bb7109ba2725826dd335882fc9f304063e12))

## [0.15.0](https://github.com/observecraft/observecraft/compare/v0.14.0...v0.15.0) (2026-11-06)


### Features

* **integrations:** authentik events as logs ([eee97e8](https://github.com/observecraft/observecraft/commit/eee97e8160cbb503a2b912f3c3655bc702008c2d))

## [0.14.0](https://github.com/observecraft/observecraft/compare/v0.13.0...v0.14.0) (2026-11-06)


### Features

* **intake:** ingest is unlimited by default; instance admins can limit an organization ([b0c3348](https://github.com/observecraft/observecraft/commit/b0c33482c4ce6cb5e33da7b084161db8d349d12a))
* **logs:** log normalization in Rust, row for row as Vector's normalize.vrl ([a64306e](https://github.com/observecraft/observecraft/commit/a64306ee3d51921e142e4d11fbb13d756adc3713))
* **logs:** switching to the Kafka ingester starts where the earlier path stopped ([35abdd4](https://github.com/observecraft/observecraft/commit/35abdd45e706200a21521788b3f50cd157d5da6f))
* **logs:** the server reads the log topics from Kafka itself (OC_LOG_INGEST=kafka) ([bcfaa7d](https://github.com/observecraft/observecraft/commit/bcfaa7d1e4bc6c1c4cc192de4a9694d06e8b200e))
* **logs:** the server's Kafka log ingester is the default log path ([d9558f1](https://github.com/observecraft/observecraft/commit/d9558f150ff5fa91fa1ee1dc2436cf67001723b7))


### Bug fixes

* **logs:** the server starts while Kafka is unreachable ([37d38f5](https://github.com/observecraft/observecraft/commit/37d38f5df707723ba2f2b5717e8088abea3b26a2))
* **metrics:** keep ~3M active series flowing: series cache and collector memory defaults ([e70e975](https://github.com/observecraft/observecraft/commit/e70e975febfa9bbe16a6496d3767fa2de87eb2a7))


### Performance

* **intake:** an org's records spread over the topic's 12 partitions ([7050d87](https://github.com/observecraft/observecraft/commit/7050d87d77191e91c1cbf4ba59b7e0a2ddf7a9a8))
* **logs:** a partition's next batch is fetched while the last one is stored ([3c5fb5e](https://github.com/observecraft/observecraft/commit/3c5fb5e3915b6b92c41d75d3a56ecc25e31071b1))
* **logs:** larger, cheaper Kafka ingest batches ([f149b0c](https://github.com/observecraft/observecraft/commit/f149b0cc40dc8f4a68fccd4f45b47d48f30001bd))
* **logs:** lighter Kafka ingest path: live tail on demand, typed admission, unindexed-only raw copy ([9b3d40c](https://github.com/observecraft/observecraft/commit/9b3d40ce31972dff04db1fcef74b05b75ad7cc1c))
* **logs:** the Kafka ingester stores log attributes once, in attr ([a676d39](https://github.com/observecraft/observecraft/commit/a676d399d51a26c4f2c57f9d0e50804de633fc25))


### Documentation

* **benchmarks:** logs and metrics after the Kafka log ingester ([ae9c3dc](https://github.com/observecraft/observecraft/commit/ae9c3dc6c805c14be7014c41206779a87a08f3f8))

## [0.13.0](https://github.com/observecraft/observecraft/compare/v0.12.2...v0.13.0) (2026-11-04)


### Features

* **ci:** GitLab CI integration that pulls pipelines through GitLab's API ([c62ac68](https://github.com/observecraft/observecraft/commit/c62ac68a1881e6b6eb6636b2bf3f6f226807e21a))
* **cloud-cost:** recommendations for AWS and Azure resources ([a78d7c7](https://github.com/observecraft/observecraft/commit/a78d7c7fdf079ebb6dcc6c3b6f44f017bf1859ac))

## [0.12.2](https://github.com/observecraft/observecraft/compare/v0.12.1...v0.12.2) (2026-11-04)


### Bug fixes

* **helm:** bound the collector's memory on a Kafka backlog, optional KEDA scaling on consumer lag ([877cc30](https://github.com/observecraft/observecraft/commit/877cc30aaaf94b98e94954b6cc14b1e0bff144c8))

## [0.12.1](https://github.com/observecraft/observecraft/compare/v0.12.0...v0.12.1) (2026-11-03)


### Bug fixes

* **apm:** a service page shows its primary operation, inferred dependencies and statement shapes ([da7c974](https://github.com/observecraft/observecraft/commit/da7c974a1fee666a1dcb0f9cd34c285d4fd85bdb))
* **apm:** infer a dependency's host from the URL of its HTTP calls ([5120576](https://github.com/observecraft/observecraft/commit/51205766ea6ca844e656f3374df7dcad1ff3db43))
* **metrics:** a metric nobody sent has no data instead of a 400 ([1065cfb](https://github.com/observecraft/observecraft/commit/1065cfb192c7d5897e2082318a318d9c78fe393a))
* read ClickHouse rows without the client's schema validation ([bc6e935](https://github.com/observecraft/observecraft/commit/bc6e935cc4289ed9ee5b09eec2b2eef96664c9ab))
* **web:** search boxes kept in the URL no longer lose characters ([e0a88ef](https://github.com/observecraft/observecraft/commit/e0a88ef66ae39d15f2977532d3bb503ed76a9bc4))

## [0.12.0](https://github.com/observecraft/observecraft/compare/v0.11.0...v0.12.0) (2026-11-03)


### Features

* **assist:** a run's progress as a readable timeline ([#80](https://github.com/observecraft/observecraft/issues/80)) ([9df7518](https://github.com/observecraft/observecraft/commit/9df7518b296345c6543b73cba23550c129530aea))


### Bug fixes

* **cloud-cost:** read an Azure export file again once it changed ([#81](https://github.com/observecraft/observecraft/issues/81)) ([0591501](https://github.com/observecraft/observecraft/commit/05915017a1f400ea1deee24daf4be35b7ee95118))

## [0.11.0](https://github.com/observecraft/observecraft/compare/v0.10.1...v0.11.0) (2026-11-03)


### Features

* **assist:** Assist Chat, the Ask Assist panel, settings and usage reports ([c3dbddc](https://github.com/observecraft/observecraft/commit/c3dbddca8ddf5e1b021e90abf386f6480b910d48))
* **assist:** chat with the org's data through tools, with approval for changes ([f498b3c](https://github.com/observecraft/observecraft/commit/f498b3c9f97cb77b568dcdc9eff182677b6f40fa))
* **assist:** each organization sets its own model provider ([109d6a9](https://github.com/observecraft/observecraft/commit/109d6a9c07afb4e5742c8440ec0e5b563fa265cd))
* **assist:** Investigation, Security Analyst, Agent Builder, Code, AI Credits and Usage pages ([42199fe](https://github.com/observecraft/observecraft/commit/42199fe0660a97b41cf842bea909858f2c39a1a6))
* **assist:** investigations, security verdicts, agents, credits and code sessions ([83c2a88](https://github.com/observecraft/observecraft/commit/83c2a8816678c95b378be0f1a066992a2d5a03e7))
* **cloud-cost:** read AWS and Azure bills ([#78](https://github.com/observecraft/observecraft/issues/78)) ([6fa3ff6](https://github.com/observecraft/observecraft/commit/6fa3ff6cd983a3c57a2892afda8451fbfbb91809))
* **errors:** investigate an Error Tracking issue and propose its fix with Assist ([093d6bb](https://github.com/observecraft/observecraft/commit/093d6bbf6151ae856a3604c76c698efb1382e91a))
* **incidents:** incident pages closer to the reference, investigated by Assist ([4ee1504](https://github.com/observecraft/observecraft/commit/4ee1504112e0620e041326fda2ae8411f6d12ec3))


### Bug fixes

* **assist:** Assist Chat's Reports and Settings side by side in the menu ([b83889d](https://github.com/observecraft/observecraft/commit/b83889d3cf29bc39756675d35a72ac250b3c822e))

## [0.10.1](https://github.com/observecraft/observecraft/compare/v0.10.0...v0.10.1) (2026-11-02)


### Bug fixes

* **azure:** skip the types and batches Azure Monitor refuses instead of failing the subscription ([0b26a1a](https://github.com/observecraft/observecraft/commit/0b26a1a18414f1df8fa692501c89b20ac8e1f324))

## [0.10.0](https://github.com/observecraft/observecraft/compare/v0.9.0...v0.10.0) (2026-11-02)


### Features

* **charts:** server.podLabels, for keyless cloud identities such as AKS Workload Identity ([a4c5b7f](https://github.com/observecraft/observecraft/commit/a4c5b7fa07a3a924c342f20d0661f16ed9a99734))


### Dependencies

* axum 0.8 and utoipa 6 ([4a5a628](https://github.com/observecraft/observecraft/commit/4a5a6283d0205d8d16d705b11969b6f7e27a6712))
* rand 0.10, aes-gcm 0.11, argon2 0.6, hmac 0.13, sha1/sha2 0.11 ([53fcac1](https://github.com/observecraft/observecraft/commit/53fcac11d43ad6cdeca5dc1255556cd259092fd6))
* sqlx 0.9 ([1114941](https://github.com/observecraft/observecraft/commit/1114941f18bdf720001781052db7b77e7b62d3c0))
* thiserror 2, base64 0.23, zstd 0.14, x509-cert 0.3, rusty-s3 0.11; CI on Rust 1.99 ([9a50961](https://github.com/observecraft/observecraft/commit/9a50961f0bae05e1003356202ab1293aca3bc2a1))
* tonic and prost 0.14, clickhouse 0.15, tower-http 0.7 ([5beeec7](https://github.com/observecraft/observecraft/commit/5beeec7aafe4830dd1ba050e33036737509af036))

## [0.9.0](https://github.com/observecraft/observecraft/compare/v0.8.0...v0.9.0) (2026-11-02)


### Features

* **dashboards:** AWS, Azure and Google Cloud overview and per-service dashboards ([c75c831](https://github.com/observecraft/observecraft/commit/c75c831910de0dcc830c8bc5f881c1a7055eb5cb))
* **dashboards:** every integrations-core dashboard, installed when its integration reports ([f2430a4](https://github.com/observecraft/observecraft/commit/f2430a4f0466a4b079309c9b395c0420fb45ebb5))
* **dashboards:** sunburst widgets as donuts with rings per group, total and legend ([daf1f36](https://github.com/observecraft/observecraft/commit/daf1f36aff41c77748ce2657c8ae70017f8418ca))
* **errors:** track errors as Datadog's Error Tracking does ([4d2a0ad](https://github.com/observecraft/observecraft/commit/4d2a0adf6c6e9747114247f16eeec096a8070436))
* **integrations:** AWS, Azure and Google Cloud integrations with their metric crawlers ([d8e3eaf](https://github.com/observecraft/observecraft/commit/d8e3eaf0a0a59b84691151cb638db2fbf7f2911d))
* **integrations:** Community tab with integrations-extras in place of the marketplace ([f85ea8f](https://github.com/observecraft/observecraft/commit/f85ea8f6a5b099a340d2b2caad68ddeeb1c7b75b))
* **integrations:** integrations-core catalog, original logos and integration details ([d343bad](https://github.com/observecraft/observecraft/commit/d343bad7795ebca8743394090510e19e49bc8d10))
* **integrations:** integrations-extras community checks and log integrations, Traefik shown as Traefik ([cd64ed3](https://github.com/observecraft/observecraft/commit/cd64ed333bacaa17cc60e37272e90da683b279fa))
* **kubernetes:** Kubernetes integration, autoscaling, remediation and live rollouts ([a46c54e](https://github.com/observecraft/observecraft/commit/a46c54eba57df4f317719708a97ea0e04647b549))
* **logs:** grok rubyhash filter ([f4e559b](https://github.com/observecraft/observecraft/commit/f4e559b4c55f5d171d68952c11a09caefb513b66))
* **network:** add shared grouping icons and service map logos ([#70](https://github.com/observecraft/observecraft/issues/70)) ([06a849e](https://github.com/observecraft/observecraft/commit/06a849e00f640b4115c3b879f316e1e1a60899b3))
* **on-call:** empty states, policy dialog and page review analytics ([b1312d2](https://github.com/observecraft/observecraft/commit/b1312d2d4076e552d009b783a26a063cc6b66288))
* **web:** product intro pages for products without data ([6319cb0](https://github.com/observecraft/observecraft/commit/6319cb0ddbb83d2fb6ac7647c58b76cd9fa2fecb))


### Bug fixes

* **apm:** keep long resources inside the attention cards ([bff4981](https://github.com/observecraft/observecraft/commit/bff4981e0cfe61dac9e6d68d86a860e57276a093))
* **cloud-cost:** escape service names in the waterfall tooltip ([7879b29](https://github.com/observecraft/observecraft/commit/7879b29647667007f932c9538ef7c0c263911000))
* **integrations:** CodeQL findings in SVG sanitizing, README comments, entity decoding and the AWS forwarder link ([373cba8](https://github.com/observecraft/observecraft/commit/373cba80cea9d2626a3dc0681e39a595f952948c))
* **integrations:** each SVG sanitizer removal repeats on its own until stable ([c2f6fe1](https://github.com/observecraft/observecraft/commit/c2f6fe1ac3709a61c366b009594c246a21b30aff))
* **integrations:** SVG sanitizer loops written inline, one replacement per statement ([79a0021](https://github.com/observecraft/observecraft/commit/79a002135449bd0337ab3fc78d6661d8118c4a29))
* **logs:** integration pipelines from every integrations-core integration compile ([6dae575](https://github.com/observecraft/observecraft/commit/6dae575d0d69eb42eaafac6634bdad04488e9ca5))
* **logs:** read the level of lines that pad it ([8a087df](https://github.com/observecraft/observecraft/commit/8a087dfa4bc3664e278af36055568194e67d1518))


### Performance

* **dashboards:** reduce one-value widgets on the server and send series compactly ([ac1833d](https://github.com/observecraft/observecraft/commit/ac1833d08ee673873d366336baa7eda820daf506))


### Documentation

* add maintainer sponsorship links ([a733322](https://github.com/observecraft/observecraft/commit/a73332269ecadd2bb698513776b3f2517516e300))
* integrations-extras notes ([1d6af82](https://github.com/observecraft/observecraft/commit/1d6af8229107efd960dceeecb1db0a4da3e06a98))
* integrations, cloud and Kubernetes notes for agents and the README ([9fdf939](https://github.com/observecraft/observecraft/commit/9fdf9397ed34c6dcc306d37642321c4a3a9e4d20))
* **integrations:** guide to installing and building integrations, linked from Community ([7707001](https://github.com/observecraft/observecraft/commit/7707001d086aafb362b015742bae322847849774))
* refresh README screenshots with current UI ([5e8cfd3](https://github.com/observecraft/observecraft/commit/5e8cfd3a27f1a497596183383b0c1d07d740d83d))


### Dependencies

* bump oras-project/setup-oras ([29f8edf](https://github.com/observecraft/observecraft/commit/29f8edf480381fc39d14fb235635d6f693bb4a6f))
* bump rust in /server in the docker group ([c710ca3](https://github.com/observecraft/observecraft/commit/c710ca3e7ec46b134c02aa4c529470953f2cc48c))
* bump the npm group across 1 directory with 6 updates ([e80b527](https://github.com/observecraft/observecraft/commit/e80b5273657527032b15fc261ac4365ce7a63f21))
* React 19, react-grid-layout 2, simple-icons 16 and the other npm major updates (TypeScript stays on 5) ([43bfa17](https://github.com/observecraft/observecraft/commit/43bfa17b81d9b565ad45c71371801ac0098c2c10))
* regenerate logos and cloud artwork for @iconify-json/logos 1.2.18 ([9549a9d](https://github.com/observecraft/observecraft/commit/9549a9d67c9420f97e937b5652db444a09de3eed))

## [0.8.0](https://github.com/observecraft/observecraft/compare/v0.7.1...v0.8.0) (2026-11-01)


### Features

* **ingestion:** preserve JSON log identities across Kafka replay ([1efeb61](https://github.com/observecraft/observecraft/commit/1efeb61b53532410f09fdf872e68cba2f36abdaf))
* **logs:** deduplicate replayed storage and aggregate event identities ([f66016a](https://github.com/observecraft/observecraft/commit/f66016af2055d3280ee2442b9026ecf952fa7975))


### Bug fixes

* **apm:** preserve span aggregate metrics after ingestion rebase ([97c4a8d](https://github.com/observecraft/observecraft/commit/97c4a8d98c91ff4c6df54d6f442cd3b54a854db6))
* **benchmarks:** pin proxy peers to configured upstreams ([a6ea6d6](https://github.com/observecraft/observecraft/commit/a6ea6d6c558d4b2031c5766c179116e3249e86a9))
* **ingestion:** align replay checks with rebased migrations ([b8256ee](https://github.com/observecraft/observecraft/commit/b8256eecbefedc5f7cea27cd85f352e7ee107676))
* **ingestion:** preserve OTLP log identities across Kafka replay ([055f06d](https://github.com/observecraft/observecraft/commit/055f06d21dc0f32c82a5082de8b031fb2829271c))
* **ingestion:** retain Kafka ownership for new RUM exporters ([4206e93](https://github.com/observecraft/observecraft/commit/4206e93bdba928a5609c83d0fce9945441839dee))
* **ingestion:** retain Kafka ownership through export and repair late rollups ([e0bc973](https://github.com/observecraft/observecraft/commit/e0bc97392b2dd6ff66baf04a4f6758eb473273ca))
* **ingestion:** scope storage pools to each server runtime ([a460bfe](https://github.com/observecraft/observecraft/commit/a460bfe4b3ae07b06683e924b34e00308dcfb576))
* **logs:** bound aggregate memory and preserve raw retention during backfill ([1924d52](https://github.com/observecraft/observecraft/commit/1924d52a1e76a9c5c40d7180509a791cf7514e60))
* **logs:** coordinate durable index quotas across API replicas ([fbcb3e9](https://github.com/observecraft/observecraft/commit/fbcb3e952de8220ffed6812cf1c44517bf68d10d))
* **logs:** deduplicate generated metric contributions through replay ([b3c50ea](https://github.com/observecraft/observecraft/commit/b3c50eac00e83fdfcd9a438f2a6d074069d9e577))
* **logs:** persist generated metric exports before acknowledging ingestion ([042586a](https://github.com/observecraft/observecraft/commit/042586a0f30f4599b3b956310099157162c406d5))
* **logs:** preserve quota admissions across failed writes and replay ([6a5f7c9](https://github.com/observecraft/observecraft/commit/6a5f7c9a316ddc693a5731507b82543696b4e4ee))
* **tests:** handle billing month boundaries and JSON responses ([7f677da](https://github.com/observecraft/observecraft/commit/7f677da04552c2480972457d52d4baae99776ff8))


### Performance

* **ingestion:** add isolated throughput and backpressure benchmarks ([4daf1ee](https://github.com/observecraft/observecraft/commit/4daf1ee6919e7e39c7a69ca6df39ea7164d38f34))
* **ingestion:** expose bounded stage timing histograms ([29d1f09](https://github.com/observecraft/observecraft/commit/29d1f09be26ab079c0e0f4d5d9f173a6b52942d0))
* **logs:** coalesce indexed writes and reuse storage connections ([dcac9ca](https://github.com/observecraft/observecraft/commit/dcac9cad4ca59d6586a436d02c0b0f838ed44d6a))
* **logs:** release quota gates before bounded storage IO ([df43252](https://github.com/observecraft/observecraft/commit/df43252311ceda2d985fbb1079fd0f3fc0b66ae8))
* **logs:** skip unused Vector resource and identity work ([ec3142e](https://github.com/observecraft/observecraft/commit/ec3142ea5333f89a3260542ecc60532babc745e9))
* **metrics:** coalesce bounded outbox exports across spool entries ([e0e977b](https://github.com/observecraft/observecraft/commit/e0e977b304d8c7ba32f82b601fa736d3ad7b96b1))


### Documentation

* **contributing:** preserve commits with linear rebase merges ([95904f6](https://github.com/observecraft/observecraft/commit/95904f6fb0c3165d637b30d4462ac48110c8ceca))
* **ingestion:** record batching and sustained-load validation ([58dec1d](https://github.com/observecraft/observecraft/commit/58dec1d416361a239ad896ed012a5e36a9e82132))

## [0.7.1](https://github.com/observecraft/observecraft/compare/v0.7.0...v0.7.1) (2026-10-31)


### Bug fixes

* **helm:** keep Kafka data out of the volume root ([#55](https://github.com/observecraft/observecraft/issues/55)) ([59f07b1](https://github.com/observecraft/observecraft/commit/59f07b11b04a09fc9a8d940e6a44f82eae37320a))

## [0.7.0](https://github.com/observecraft/observecraft/compare/v0.6.0...v0.7.0) (2026-10-31)


### Features

* Synthetics, RUM, Session Replay, Cloud SIEM, Cloud Security and App & API Protection ([#52](https://github.com/observecraft/observecraft/issues/52)) ([f795222](https://github.com/observecraft/observecraft/commit/f79522275ecaa9d558812311638613c9b6afc560))
* Workload Protection, AI Guard, APM Settings and Logs Configuration ([#54](https://github.com/observecraft/observecraft/issues/54)) ([e494ff4](https://github.com/observecraft/observecraft/commit/e494ff4c429b329df0bc1b6c21a49da41761562c))


### Dependencies

* bump echarts from 5.5.1 to 6.1.0 in /web ([#31](https://github.com/observecraft/observecraft/issues/31)) ([6b3c232](https://github.com/observecraft/observecraft/commit/6b3c23296a7662352e83d866df4839d53158e46e))

## [0.6.0](https://github.com/observecraft/observecraft/compare/v0.5.1...v0.6.0) (2026-10-31)


### ⚠ BREAKING CHANGES

* Cloud Cost, Code Security, Kafka ingestion buffer, APM and portal pages ([#49](https://github.com/observecraft/observecraft/issues/49))

### Features

* Cloud Cost, Code Security, Kafka ingestion buffer, APM and portal pages ([#49](https://github.com/observecraft/observecraft/issues/49)) ([657e583](https://github.com/observecraft/observecraft/commit/657e583efea3fb85dc991bc2752eb6a3e5c93694))


### Bug fixes

* **security:** code scanning findings and vulnerable dependencies ([#51](https://github.com/observecraft/observecraft/issues/51)) ([0c9e1bd](https://github.com/observecraft/observecraft/commit/0c9e1bdc8f8ae4dbe19b8b384c9b13758e54c19a))

## [0.5.1](https://github.com/observecraft/observecraft/compare/v0.5.0...v0.5.1) (2026-10-30)


### Bug fixes

* **ci:** stabilize release checks and reduce pipeline build costs ([#47](https://github.com/observecraft/observecraft/issues/47)) ([7991aff](https://github.com/observecraft/observecraft/commit/7991affe14592ce3f5ae8ba44979c1fd14b9092e))

## [0.5.0](https://github.com/observecraft/observecraft/compare/v0.4.0...v0.5.0) (2026-10-29)


### ⚠ BREAKING CHANGES

* dashboard widget cache across live loads, explicit Valkey password with existing secrets ([#45](https://github.com/observecraft/observecraft/issues/45))

### Features

* **api:** Datadog-compatible management API for Terraform, Pulumi and SDKs ([#44](https://github.com/observecraft/observecraft/issues/44)) ([0c363ee](https://github.com/observecraft/observecraft/commit/0c363ee58719536b02857d0c518c8998d3d95f5a))


### Bug fixes

* dashboard widget cache across live loads, explicit Valkey password with existing secrets ([#45](https://github.com/observecraft/observecraft/issues/45)) ([f3741d4](https://github.com/observecraft/observecraft/commit/f3741d4b8045c82bdcfe202ddf9ef3062ae7a5e5))

## [0.4.0](https://github.com/observecraft/observecraft/compare/v0.3.2...v0.4.0) (2026-10-29)


### ⚠ BREAKING CHANGES

* **storage:** telemetry storage at SaaS scale ([#42](https://github.com/observecraft/observecraft/issues/42))

### Performance

* **storage:** telemetry storage at SaaS scale ([#42](https://github.com/observecraft/observecraft/issues/42)) ([f6450b8](https://github.com/observecraft/observecraft/commit/f6450b839021afc6a5e10ca778ac5d0111cf6bab))

## [0.3.2](https://github.com/observecraft/observecraft/compare/v0.3.1...v0.3.2) (2026-10-29)


### Bug fixes

* **ci:** build the release provenance like attest-build-provenance and tolerate re-signing ([#40](https://github.com/observecraft/observecraft/issues/40)) ([8c8376c](https://github.com/observecraft/observecraft/commit/8c8376cb1004e177ad60a2f85d31b4d060b1dac5))

## [0.3.1](https://github.com/observecraft/observecraft/compare/v0.3.0...v0.3.1) (2026-10-29)


### Bug fixes

* **ci:** include the workflow in the release image's build provenance ([#37](https://github.com/observecraft/observecraft/issues/37)) ([61883bd](https://github.com/observecraft/observecraft/commit/61883bde2e995f2b01dba15cce6bd2bcbaf094c8))

## [0.3.0](https://github.com/observecraft/observecraft/compare/v0.2.2...v0.3.0) (2026-10-28)


### Features

* **integrations:** faithful Kubernetes dashboards with units, notes and banners ([#33](https://github.com/observecraft/observecraft/issues/33)) ([77ee9c5](https://github.com/observecraft/observecraft/commit/77ee9c59ad33d4de0b58aba9358982f346be922b))


### Bug fixes

* **sso:** accept OIDC issuers that end with a slash ([#32](https://github.com/observecraft/observecraft/issues/32)) ([fa71aa4](https://github.com/observecraft/observecraft/commit/fa71aa4d1d6ed0fdb13d2ab9f7250b466498688b))

## [0.2.2](https://github.com/observecraft/observecraft/compare/v0.2.1...v0.2.2) (2026-10-27)


### ⚠ BREAKING CHANGES

* **metrics:** collectors write to the new metric storage. Existing metric history in the old exporter tables is not migrated and is no longer queried. The old tables remain until their TTL expires. Review the metrics storage ADR before upgrading.

### Features

* **integrations:** add live Kubernetes dashboards and shared queries ([#29](https://github.com/observecraft/observecraft/issues/29)) ([52fb11e](https://github.com/observecraft/observecraft/commit/52fb11ed2048445e164b6f5ad65c39d88c2e4b25))
* **metrics:** series, samples and rollups storage ([#28](https://github.com/observecraft/observecraft/issues/28)) ([ed49350](https://github.com/observecraft/observecraft/commit/ed49350476768b84de261897be51a09e06ca068f))


### Bug fixes

* **metrics:** require a present tag value for wildcard tag filters, preventing unrelated workloads from inflating dashboard totals.
* **collector:** store attribute maps in a stable order ([#26](https://github.com/observecraft/observecraft/issues/26)) ([bd59299](https://github.com/observecraft/observecraft/commit/bd592996928a26b3fdffbeac81d8cd1e1b9e2432))


### Dependencies

* Bump @remix-run/router and react-router-dom in /web ([#21](https://github.com/observecraft/observecraft/issues/21)) ([530c3cb](https://github.com/observecraft/observecraft/commit/530c3cb38076093902bace3f16bcaa0a90e10266))
* Bump vite from 5.4.11 to 8.3.5 in /web ([#22](https://github.com/observecraft/observecraft/issues/22)) ([45e3738](https://github.com/observecraft/observecraft/commit/45e3738cafcefd1122d569e5542f0b30060119a2))
* upgrade React Router to 7.18.4 ([#30](https://github.com/observecraft/observecraft/issues/30)) ([8d3c8d6](https://github.com/observecraft/observecraft/commit/8d3c8d60956f485071f9e8b1fa0aa4d4b87978ff))

## [0.2.1](https://github.com/observecraft/observecraft/compare/v0.2.0...v0.2.1) (2026-10-26)


### Bug fixes

* **clickhouse:** keep a small bundled ClickHouse from restarting under load ([#25](https://github.com/observecraft/observecraft/issues/25)) ([7612916](https://github.com/observecraft/observecraft/commit/7612916a5112df86ac239d835de908dd0468307e))
* **sso:** send a User-Agent to the OIDC identity provider ([#23](https://github.com/observecraft/observecraft/issues/23)) ([847b576](https://github.com/observecraft/observecraft/commit/847b5765dc082e652e8becb0e75b2ce1be4450f1))

## [0.2.0](https://github.com/observecraft/observecraft/compare/v0.1.0...v0.2.0) (2026-10-26)


### Features

* **helm:** Artifact Hub listing for both charts ([#19](https://github.com/observecraft/observecraft/issues/19)) ([fa27c7e](https://github.com/observecraft/observecraft/commit/fa27c7ee56e141125ffeab3d8b9a0fd1eb969db7))

## 0.1.0 (2026-10-26)


### Features

* Datadog-compatible intake, Helm charts and new product pages ([#2](https://github.com/observecraft/observecraft/issues/2)) ([6f7511a](https://github.com/observecraft/observecraft/commit/6f7511ae38ebfa230ed3a0d38f2438e9f87c7827))
