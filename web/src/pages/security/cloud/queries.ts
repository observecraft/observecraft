// TanStack Query bindings for Cloud Security.
import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  getCloudSecuritySummary,
  getCve,
  listInfraPackages,
  exploreInfraVulnerabilities,
  listInfraVulnerabilities,
  listMisconfigurations,
  listPostureScans,
  listResourceCategories,
  scanAccountNow,
  searchCves,
  triageFinding,
  type CveQuery,
  type FindingStatus,
  type VulnExploreRequest,
} from '../../../api/cloudSecurity/client';

const keys = { all: ['cloud-security'] as const };

export const useCloudSummary = () => useQuery({ queryKey: [...keys.all, 'summary'], queryFn: getCloudSecuritySummary, refetchInterval: 120_000 });
export const useMisconfigurations = (status: FindingStatus) =>
  useQuery({ queryKey: [...keys.all, 'misconfigs', status], queryFn: () => listMisconfigurations(status), placeholderData: keepPreviousData });
/** The Vulnerabilities page's groups and facets, computed by the server. */
export const useVulnExplore = (req: VulnExploreRequest) =>
  useQuery({ queryKey: [...keys.all, 'vulns', 'explore', req], queryFn: () => exploreInfraVulnerabilities(req), placeholderData: keepPreviousData });
/** One advisory's occurrences, for a drawer. */
export const useAdvisoryVulnerabilities = (advisory: string | null, status: FindingStatus) =>
  useQuery({ queryKey: [...keys.all, 'vulns', status, advisory], queryFn: () => listInfraVulnerabilities(status, advisory!), enabled: !!advisory });
export const useResourceCategories = () => useQuery({ queryKey: [...keys.all, 'resources'], queryFn: listResourceCategories });
export const useInfraPackages = () => useQuery({ queryKey: [...keys.all, 'packages'], queryFn: listInfraPackages });
export const useCves = (q: CveQuery) => useQuery({ queryKey: [...keys.all, 'cves', q], queryFn: () => searchCves(q), placeholderData: keepPreviousData });
export const useCve = (id: string | null) => useQuery({ queryKey: [...keys.all, 'cve', id], queryFn: () => getCve(id!), enabled: !!id });

/** Each cloud account's latest posture scan; polled faster while one is queued or running. */
export const usePostureScans = () =>
  useQuery({
    queryKey: [...keys.all, 'scans'],
    queryFn: listPostureScans,
    refetchInterval: (q) => (q.state.data?.accounts.some((a) => a.status === 'queued' || a.status === 'running') ? 15_000 : 120_000),
  });

export function useScanNow() {
  const qc = useQueryClient();
  return useMutation({ mutationFn: scanAccountNow, onSuccess: () => qc.invalidateQueries({ queryKey: [...keys.all, 'scans'] }) });
}

export function useTriage() {
  const qc = useQueryClient();
  return useMutation({ mutationFn: ({ key, status }: { key: string; status: 'open' | 'muted' }) => triageFinding(key, status), onSuccess: () => qc.invalidateQueries({ queryKey: keys.all }) });
}
