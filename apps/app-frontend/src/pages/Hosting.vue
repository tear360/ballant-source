<script setup lang="ts">
import { CheckIcon, CopyIcon, PlayIcon, PlusIcon, ServerStackIcon, TrashIcon } from '@modrinth/assets'
import { defineMessages, useVIntl } from '@modrinth/ui'
import { invoke } from '@tauri-apps/api/core'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'

import { useRootBreadcrumb } from '@/shared/breadcrumbs'

defineOptions({ name: 'HostingPage' })

type HostingServer = {
	id: string
	name: string
	software: string
	mc_version: string
	port: number
	running: boolean
	address: string | null
	tunnel_error: string | null
}

const { formatMessage } = useVIntl()
const messages = defineMessages({
	title: { id: 'hosting.local.title', defaultMessage: 'Héberger un serveur' },
	subtitle: {
		id: 'hosting.local.subtitle',
		defaultMessage:
			'Héberge un serveur Minecraft sur ton PC. Tes amis rejoignent avec l’adresse affichée.',
	},
	create: { id: 'hosting.local.create', defaultMessage: 'Créer un serveur' },
	cancel: { id: 'hosting.local.cancel', defaultMessage: 'Annuler' },
	name: { id: 'hosting.local.name', defaultMessage: 'Nom du serveur' },
	namePlaceholder: { id: 'hosting.local.name-placeholder', defaultMessage: 'Mon serveur' },
	software: { id: 'hosting.local.software', defaultMessage: 'Logiciel' },
	version: { id: 'hosting.local.version', defaultMessage: 'Version Minecraft' },
	submit: { id: 'hosting.local.submit', defaultMessage: 'Créer' },
	creating: { id: 'hosting.local.creating', defaultMessage: 'Création en cours...' },
	empty: {
		id: 'hosting.local.empty',
		defaultMessage: 'Aucun serveur. Crée ton premier serveur pour commencer.',
	},
	start: { id: 'hosting.local.start', defaultMessage: 'Démarrer' },
	starting: { id: 'hosting.local.starting', defaultMessage: 'Démarrage...' },
	stop: { id: 'hosting.local.stop', defaultMessage: 'Arrêter' },
	remove: { id: 'hosting.local.remove', defaultMessage: 'Supprimer' },
	online: { id: 'hosting.local.online', defaultMessage: 'En ligne' },
	offline: { id: 'hosting.local.offline', defaultMessage: 'Arrêté' },
	address: { id: 'hosting.local.address', defaultMessage: 'Adresse pour tes amis' },
	connecting: {
		id: 'hosting.local.connecting',
		defaultMessage: 'Préparation du tunnel...',
	},
	localAddress: { id: 'hosting.local.local-address', defaultMessage: 'Adresse locale' },
	copied: { id: 'hosting.local.copied', defaultMessage: 'Adresse copiée' },
	copy: { id: 'hosting.local.copy', defaultMessage: 'Copier l’adresse' },
	logs: { id: 'hosting.local.logs', defaultMessage: 'Journal' },
	hideLogs: { id: 'hosting.local.hide-logs', defaultMessage: 'Cacher le journal' },
	noLogs: { id: 'hosting.local.no-logs', defaultMessage: 'Aucun journal pour le moment.' },
	versionsLoading: {
		id: 'hosting.local.versions-loading',
		defaultMessage: 'Chargement des versions...',
	},
})

const breadcrumb = useRootBreadcrumb({
	slot: 'root',
	id: 'hosting',
	label: formatMessage(messages.title),
	to: '/hosting',
	visual: { type: 'icon', component: ServerStackIcon },
})
onMounted(breadcrumb.reset)

const servers = ref<HostingServer[]>([])
const loading = ref(true)
const error = ref('')
const showForm = ref(false)
const creating = ref(false)
const name = ref('')
const software = ref('vanilla')
const mcVersion = ref('')
const versions = ref<string[]>([])
const versionsLoading = ref(false)
const busyId = ref<string | null>(null)
const logsId = ref<string | null>(null)
const logs = ref<string[]>([])
const copied = ref(false)

const softwareOptions = [
	{ value: 'vanilla', label: 'Vanilla' },
	{ value: 'paper', label: 'Paper' },
	{ value: 'purpur', label: 'Purpur' },
	{ value: 'fabric', label: 'Fabric' },
]

const errorText = computed(() => {
	if (!error.value) return ''
	return error.value.replace(/^Error:\s*/i, '')
})

async function refresh() {
	try {
		servers.value = await invoke<HostingServer[]>('plugin:hosting|hosting_list')
	} catch (e) {
		console.error('hosting_list failed', e)
	} finally {
		loading.value = false
	}
}

async function loadVersions() {
	versionsLoading.value = true
	versions.value = []
	try {
		const list = await invoke<string[]>('plugin:hosting|hosting_versions', {
			software: software.value,
		})
		versions.value = list
		if (list.length && !list.includes(mcVersion.value)) mcVersion.value = list[0]
	} catch (e) {
		error.value = String(e)
	} finally {
		versionsLoading.value = false
	}
}

watch(software, () => {
	loadVersions()
})

async function openCreate() {
	error.value = ''
	showForm.value = true
	if (!versions.value.length) await loadVersions()
}

async function createServer() {
	error.value = ''
	if (!name.value.trim() || !mcVersion.value) return
	creating.value = true
	try {
		await invoke('plugin:hosting|hosting_create', {
			name: name.value,
			software: software.value,
			mcVersion: mcVersion.value,
		})
		name.value = ''
		showForm.value = false
		await refresh()
	} catch (e) {
		error.value = String(e)
	} finally {
		creating.value = false
	}
}

async function startServer(server: HostingServer) {
	error.value = ''
	busyId.value = server.id
	try {
		await invoke('plugin:hosting|hosting_start', { id: server.id })
		await refresh()
	} catch (e) {
		error.value = String(e)
	} finally {
		busyId.value = null
	}
}

async function stopServer(server: HostingServer) {
	error.value = ''
	busyId.value = server.id
	try {
		await invoke('plugin:hosting|hosting_stop', { id: server.id })
		await refresh()
	} catch (e) {
		error.value = String(e)
	} finally {
		busyId.value = null
	}
}

async function deleteServer(server: HostingServer) {
	error.value = ''
	busyId.value = server.id
	try {
		await invoke('plugin:hosting|hosting_delete', { id: server.id })
		if (logsId.value === server.id) logsId.value = null
		await refresh()
	} catch (e) {
		error.value = String(e)
	} finally {
		busyId.value = null
	}
}

async function toggleLogs(server: HostingServer) {
	if (logsId.value === server.id) {
		logsId.value = null
		return
	}
	logsId.value = server.id
	await loadLogs()
}

async function loadLogs() {
	if (!logsId.value) return
	try {
		logs.value = await invoke<string[]>('plugin:hosting|hosting_logs', {
			id: logsId.value,
		})
	} catch (e) {
		console.error('hosting_logs failed', e)
	}
}

async function copyAddress(address: string) {
	try {
		await navigator.clipboard.writeText(address)
		copied.value = true
		setTimeout(() => (copied.value = false), 2000)
	} catch (e) {
		console.error('clipboard failed', e)
	}
}

let refreshTimer: ReturnType<typeof setInterval> | undefined
let logsTimer: ReturnType<typeof setInterval> | undefined

onMounted(() => {
	refresh()
	refreshTimer = setInterval(refresh, 3000)
	logsTimer = setInterval(loadLogs, 1500)
})

onUnmounted(() => {
	clearInterval(refreshTimer)
	clearInterval(logsTimer)
})
</script>

<template>
	<div class="box-border h-full overflow-y-auto p-6">
		<div class="mx-auto flex max-w-4xl flex-col gap-6">
			<div class="flex items-start justify-between gap-4">
				<div class="flex items-center gap-3">
					<ServerStackIcon class="h-8 w-8 text-brand" />
					<div>
						<h1 class="text-2xl font-bold text-contrast">
							{{ formatMessage(messages.title) }}
						</h1>
						<p class="text-secondary">{{ formatMessage(messages.subtitle) }}</p>
					</div>
				</div>
				<button
					class="flex shrink-0 items-center gap-2 rounded-lg bg-brand px-4 py-2 font-semibold text-[var(--color-accent-contrast)] transition hover:brightness-110"
					@click="openCreate"
				>
					<PlusIcon class="h-4 w-4" />
					{{ formatMessage(messages.create) }}
				</button>
			</div>

			<div
				v-if="errorText"
				class="rounded-lg border border-red-500/40 bg-red-500/10 px-4 py-3 text-sm text-red-400"
			>
				{{ errorText }}
			</div>

			<div v-if="showForm" class="rounded-xl bg-bg-raised p-5 shadow-card">
				<div class="grid gap-4 md:grid-cols-3">
					<label class="flex flex-col gap-1 md:col-span-3">
						<span class="text-sm font-medium text-secondary">{{ formatMessage(messages.name) }}</span>
						<input
							v-model="name"
							type="text"
							:placeholder="formatMessage(messages.namePlaceholder)"
							class="rounded-lg border border-divider bg-surface px-3 py-2 text-contrast outline-none focus:border-brand"
						/>
					</label>
					<label class="flex flex-col gap-1">
						<span class="text-sm font-medium text-secondary">
							{{ formatMessage(messages.software) }}
						</span>
						<select
							v-model="software"
							class="rounded-lg border border-divider bg-surface px-3 py-2 text-contrast outline-none focus:border-brand"
						>
							<option v-for="option in softwareOptions" :key="option.value" :value="option.value">
								{{ option.label }}
							</option>
						</select>
					</label>
					<label class="flex flex-col gap-1">
						<span class="text-sm font-medium text-secondary">
							{{ formatMessage(messages.version) }}
						</span>
						<select
							v-model="mcVersion"
							:disabled="versionsLoading || !versions.length"
							class="rounded-lg border border-divider bg-surface px-3 py-2 text-contrast outline-none focus:border-brand disabled:opacity-50"
						>
							<option v-if="versionsLoading" value="">
								{{ formatMessage(messages.versionsLoading) }}
							</option>
							<option v-for="version in versions" :key="version" :value="version">
								{{ version }}
							</option>
						</select>
					</label>
					<div class="flex items-end gap-2">
						<button
							class="flex items-center gap-2 rounded-lg bg-brand px-4 py-2 font-semibold text-[var(--color-accent-contrast)] transition hover:brightness-110 disabled:opacity-50"
							:disabled="creating || !name.trim() || !mcVersion"
							@click="createServer"
						>
							{{ formatMessage(creating ? messages.creating : messages.submit) }}
						</button>
						<button
							class="rounded-lg px-4 py-2 font-semibold text-secondary transition hover:bg-button-bg"
							:disabled="creating"
							@click="showForm = false"
						>
							{{ formatMessage(messages.cancel) }}
						</button>
					</div>
				</div>
			</div>

			<div
				v-if="!loading && !servers.length"
				class="rounded-xl bg-bg-raised p-8 text-center text-secondary shadow-card"
			>
				{{ formatMessage(messages.empty) }}
			</div>

			<div
				v-for="server in servers"
				:key="server.id"
				class="rounded-xl bg-bg-raised p-5 shadow-card"
			>
				<div class="flex flex-wrap items-start justify-between gap-4">
					<div class="min-w-0">
						<div class="flex items-center gap-2">
							<h2 class="truncate text-lg font-bold text-contrast">{{ server.name }}</h2>
							<span
								class="rounded-full px-2 py-0.5 text-xs font-semibold"
								:class="
									server.running
										? 'bg-green-500/15 text-green-400'
										: 'bg-surface-5 text-secondary'
								"
							>
								{{ formatMessage(server.running ? messages.online : messages.offline) }}
							</span>
						</div>
						<p class="text-sm capitalize text-secondary">
							{{ server.software }} · {{ server.mc_version }}
						</p>
					</div>
					<div class="flex flex-wrap items-center gap-2">
						<button
							v-if="!server.running"
							class="flex items-center gap-2 rounded-lg bg-brand px-4 py-2 font-semibold text-[var(--color-accent-contrast)] transition hover:brightness-110 disabled:opacity-50"
							:disabled="busyId === server.id"
							@click="startServer(server)"
						>
							<PlayIcon class="h-4 w-4" />
							{{
								formatMessage(busyId === server.id ? messages.starting : messages.start)
							}}
						</button>
						<button
							v-else
							class="rounded-lg bg-surface-5 px-4 py-2 font-semibold text-contrast transition hover:brightness-110 disabled:opacity-50"
							:disabled="busyId === server.id"
							@click="stopServer(server)"
						>
							{{ formatMessage(messages.stop) }}
						</button>
						<button
							class="rounded-lg px-3 py-2 text-secondary transition hover:bg-button-bg hover:text-red-400 disabled:opacity-50"
							:disabled="busyId === server.id"
							:title="formatMessage(messages.remove)"
							@click="deleteServer(server)"
						>
							<TrashIcon class="h-4 w-4" />
						</button>
					</div>
				</div>

				<div v-if="server.running" class="mt-4 grid gap-3 md:grid-cols-2">
					<div class="rounded-lg bg-surface p-3">
						<div class="text-xs font-medium text-secondary">
							{{ formatMessage(messages.address) }}
						</div>
						<div v-if="server.address" class="mt-1 flex items-center justify-between gap-2">
							<code class="select-all break-all font-mono text-base text-contrast">
								{{ server.address }}
							</code>
							<button
								class="flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-sm text-brand transition hover:bg-button-bg"
								:title="formatMessage(messages.copy)"
								@click="copyAddress(server.address)"
							>
								<CheckIcon v-if="copied" class="h-4 w-4" />
								<CopyIcon v-else class="h-4 w-4" />
								{{ copied ? formatMessage(messages.copied) : '' }}
							</button>
						</div>
						<div v-else-if="server.tunnel_error" class="mt-1 text-sm text-red-400">
							{{ server.tunnel_error }}
						</div>
						<div v-else class="mt-1 text-sm text-secondary">
							{{ formatMessage(messages.connecting) }}
						</div>
					</div>
					<div class="rounded-lg bg-surface p-3">
						<div class="text-xs font-medium text-secondary">
							{{ formatMessage(messages.localAddress) }}
						</div>
						<code class="mt-1 block select-all font-mono text-base text-contrast">
							localhost:{{ server.port }}
						</code>
					</div>
				</div>

				<div class="mt-3">
					<button
						class="text-sm font-medium text-brand transition hover:underline"
						@click="toggleLogs(server)"
					>
						{{ formatMessage(logsId === server.id ? messages.hideLogs : messages.logs) }}
					</button>
					<div
						v-if="logsId === server.id"
						class="mt-2 max-h-64 overflow-y-auto rounded-lg bg-surface p-3 font-mono text-xs text-secondary"
					>
						<div v-if="!logs.length">{{ formatMessage(messages.noLogs) }}</div>
						<div v-for="(line, index) in logs" :key="index" class="whitespace-pre-wrap break-all">
							{{ line }}
						</div>
					</div>
				</div>
			</div>
		</div>
	</div>
</template>
