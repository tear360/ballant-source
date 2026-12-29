import { Channel, invoke } from '@tauri-apps/api/core'

export type HostingCreateProgress = {
	stage: 'preparing' | 'download' | 'java' | 'install' | 'build' | 'finalize'
	javaVersion?: number | null
	percent?: number
}

export type HostingServer = {
	id: string
	name: string
	software: string
	mc_version: string
	port: number
	memory_mb: number
	subdomain: string | null
	running: boolean
	address: string | null
	tunnel_error: string | null
	custom_address: string | null
	domain_error: string | null
	icon: string | null
}

export type HostingDomain = {
	domain: string | null
	token_set: boolean
}

export type HostingFileEntry = {
	name: string
	is_dir: boolean
	size: number
}

export type HostingPlayerEntry = {
	name: string
	uuid: string | null
}

export type HostingPlayers = {
	online: string[]
	ops: HostingPlayerEntry[]
	whitelist: HostingPlayerEntry[]
	banned: HostingPlayerEntry[]
}

export type HostingContent = {
	kind: string | null
	dir: string | null
	files: HostingFileEntry[]
}

export type HostingSearchHit = {
	project_id: string
	slug: string | null
	title: string
	description: string
	icon_url: string | null
	downloads: number
	followers: number
	author: string | null
	categories: string[]
	display_categories: string[]
	environment: string[]
	date_created: string | null
	date_modified: string | null
	color: number | null
}

export type HostingSearchResults = {
	hits: HostingSearchHit[]
	total_hits: number
}

function normalizeErrorMessage(raw: string): string {
	const trimmed = raw.trim()
	if (!trimmed || trimmed === '[object Object]') return ''
	const withoutPrefix = trimmed.replace(/^Error:\s*/i, '')
	if (withoutPrefix.startsWith('{') || withoutPrefix.startsWith('[')) {
		try {
			const parsed: unknown = JSON.parse(withoutPrefix)
			const nested = extractErrorMessage(parsed)
			if (nested) return nested
		} catch {
			// Not JSON; show the original text.
		}
	}
	return withoutPrefix
}

function extractErrorMessage(error: unknown): string {
	if (error === null || error === undefined) return ''
	if (typeof error === 'string') return normalizeErrorMessage(error)
	if (error instanceof Error) {
		const message = normalizeErrorMessage(error.message)
		if (message) return message
		return extractErrorMessage((error as { cause?: unknown }).cause)
	}
	if (typeof error === 'number' || typeof error === 'boolean') return String(error)
	if (typeof error === 'object') {
		const details = error as Record<string, unknown>
		for (const key of ['message', 'error', 'reason', 'cause', 'details']) {
			const value = details[key]
			if (value !== undefined && value !== null && value !== error) {
				const message = extractErrorMessage(value)
				if (message) return message
			}
		}
		try {
			const json = JSON.stringify(error)
			if (json && json !== '{}' && json !== '[]') return json
		} catch {
			// Fall through to the generic message below.
		}
	}
	return ''
}

export function cleanError(error: unknown): string {
	if (error === '' || error === null || error === undefined) return ''
	return extractErrorMessage(error) || 'Une erreur inconnue est survenue.'
}

export async function hostingList(): Promise<HostingServer[]> {
	return await invoke<HostingServer[]>('plugin:hosting|hosting_list')
}

export async function hostingVersions(software: string): Promise<string[]> {
	return await invoke<string[]>('plugin:hosting|hosting_versions', { software })
}

export async function hostingCreate(
	name: string,
	software: string,
	mcVersion: string,
	onProgress: (progress: HostingCreateProgress) => void,
): Promise<HostingServer> {
	return await invoke<HostingServer>('plugin:hosting|hosting_create', {
		name,
		software,
		mcVersion,
		onProgress: new Channel<HostingCreateProgress>(onProgress),
	})
}

export async function hostingStart(id: string): Promise<HostingServer> {
	return await invoke<HostingServer>('plugin:hosting|hosting_start', { id })
}

export async function hostingRetryTunnel(id: string): Promise<HostingServer> {
	return await invoke<HostingServer>('plugin:hosting|hosting_retry_tunnel', { id })
}

export async function hostingStop(id: string): Promise<HostingServer> {
	return await invoke<HostingServer>('plugin:hosting|hosting_stop', { id })
}

export async function hostingStatus(id: string): Promise<HostingServer> {
	return await invoke<HostingServer>('plugin:hosting|hosting_status', { id })
}

export async function hostingGetDomain(): Promise<HostingDomain> {
	return await invoke<HostingDomain>('plugin:hosting|hosting_get_domain')
}

export async function hostingSetDomain(
	domain: string,
	apiToken: string | null,
): Promise<HostingDomain> {
	return await invoke<HostingDomain>('plugin:hosting|hosting_set_domain', { domain, apiToken })
}

export async function hostingUpdateSettings(
	id: string,
	memoryMb: number,
	subdomain?: string | null,
): Promise<HostingServer> {
	return await invoke<HostingServer>('plugin:hosting|hosting_update_settings', {
		id,
		memoryMb,
		subdomain: subdomain ?? null,
	})
}

export async function hostingSetIcon(
	id: string,
	sourcePath: string | null,
): Promise<HostingServer> {
	return await invoke<HostingServer>('plugin:hosting|hosting_set_icon', {
		id,
		sourcePath,
	})
}

export async function hostingDelete(id: string): Promise<void> {
	await invoke('plugin:hosting|hosting_delete', { id })
}

export async function hostingLogs(id: string): Promise<string[]> {
	return await invoke<string[]>('plugin:hosting|hosting_logs', { id })
}

export async function hostingCommand(id: string, command: string): Promise<void> {
	await invoke('plugin:hosting|hosting_command', { id, command })
}

export async function hostingPlayers(id: string): Promise<HostingPlayers> {
	return await invoke<HostingPlayers>('plugin:hosting|hosting_players', { id })
}

export async function hostingFiles(id: string, path: string): Promise<HostingFileEntry[]> {
	return await invoke<HostingFileEntry[]>('plugin:hosting|hosting_files', { id, path })
}

export async function hostingReadFile(id: string, path: string): Promise<string> {
	return await invoke<string>('plugin:hosting|hosting_read_file', { id, path })
}

export async function hostingWriteFile(id: string, path: string, content: string): Promise<void> {
	await invoke('plugin:hosting|hosting_write_file', { id, path, content })
}

export async function hostingDeletePath(id: string, path: string): Promise<void> {
	await invoke('plugin:hosting|hosting_delete_path', { id, path })
}

export async function hostingCreateFile(id: string, path: string): Promise<void> {
	await invoke('plugin:hosting|hosting_create_file', { id, path })
}

export async function hostingCreateDir(id: string, path: string): Promise<void> {
	await invoke('plugin:hosting|hosting_create_dir', { id, path })
}

export async function hostingRenamePath(id: string, from: string, to: string): Promise<void> {
	await invoke('plugin:hosting|hosting_rename_path', { id, from, to })
}

export async function hostingUploadFile(
	id: string,
	path: string,
	sourcePath: string,
): Promise<void> {
	await invoke('plugin:hosting|hosting_upload_file', { id, path, sourcePath })
}

export async function hostingContent(id: string): Promise<HostingContent> {
	return await invoke<HostingContent>('plugin:hosting|hosting_content', { id })
}

export async function hostingSearchProjects(
	id: string,
	query: string,
	options?: { sort?: 'relevance' | 'downloads'; offset?: number },
): Promise<HostingSearchResults> {
	return await invoke<HostingSearchResults>('plugin:hosting|hosting_search_projects', {
		id,
		query,
		sort: options?.sort ?? 'relevance',
		offset: options?.offset ?? 0,
	})
}

export async function hostingAddContent(id: string, sourcePath: string): Promise<void> {
	await invoke('plugin:hosting|hosting_add_content', { id, sourcePath })
}

export async function hostingInstallProject(
	id: string,
	projectId: string,
	contentType: 'mod' | 'plugin',
): Promise<void> {
	await invoke('plugin:hosting|hosting_install_project', { id, projectId, contentType })
}

export function formatFileSize(bytes: number): string {
	if (bytes < 1024) return `${bytes} o`
	if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} Ko`
	return `${(bytes / (1024 * 1024)).toFixed(1)} Mo`
}
