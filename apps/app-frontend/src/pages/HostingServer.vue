<script setup lang="ts">
import {
	ArrowLeftIcon,
	CheckIcon,
	CopyIcon,
	FileTextIcon,
	FolderIcon,
	PackageIcon,
	PlayIcon,
	RefreshCwIcon,
	SaveIcon,
	ServerStackIcon,
	SpinnerIcon,
	StopCircleIcon,
	TerminalSquareIcon,
	TrashIcon,
	UploadIcon,
	UsersIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	ConfirmModal,
	defineMessages,
	IconButton,
	Input,
	NavTabs,
	useVIntl,
} from '@modrinth/ui'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import {
	cleanError,
	formatFileSize,
	hostingAddContent,
	hostingCommand,
	type HostingContent,
	hostingContent,
	hostingDelete,
	hostingDeletePath,
	type HostingFileEntry,
	hostingFiles,
	hostingLogs,
	type HostingPlayers,
	hostingPlayers,
	hostingReadFile,
	type HostingServer,
	hostingStart,
	hostingStatus,
	hostingStop,
	hostingWriteFile,
} from '@/helpers/hosting'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'

defineOptions({ name: 'HostingServerPage' })

const route = useRoute()
const router = useRouter()
const { formatMessage } = useVIntl()

const serverId = computed(() => String(route.params.id ?? ''))

const messages = defineMessages({
	back: { id: 'hosting.local.back', defaultMessage: 'Retour' },
	loading: { id: 'hosting.server.loading', defaultMessage: 'Chargement du serveur...' },
	notFound: { id: 'hosting.server.not-found', defaultMessage: 'Serveur introuvable.' },
	start: { id: 'hosting.local.start', defaultMessage: 'Démarrer' },
	restart: { id: 'hosting.local.restart', defaultMessage: 'Redémarrer' },
	starting: { id: 'hosting.local.starting', defaultMessage: 'Démarrage...' },
	stop: { id: 'hosting.local.stop', defaultMessage: 'Arrêter' },
	remove: { id: 'hosting.local.remove', defaultMessage: 'Supprimer' },
	removeConfirm: {
		id: 'hosting.local.remove-confirm',
		defaultMessage: 'Clique encore pour supprimer',
	},
	deleteTitle: { id: 'hosting.local.delete.title', defaultMessage: 'Supprimer ce serveur ?' },
	deleteDescription: {
		id: 'hosting.local.delete.description',
		defaultMessage: 'Le serveur {name} et tous ses fichiers seront supprimés définitivement.',
	},
	online: { id: 'hosting.local.online', defaultMessage: 'En ligne' },
	offline: { id: 'hosting.local.offline', defaultMessage: 'Arrêté' },
	address: { id: 'hosting.local.address', defaultMessage: 'Adresse pour tes amis' },
	connecting: { id: 'hosting.local.connecting', defaultMessage: 'Préparation du tunnel...' },
	localAddress: { id: 'hosting.local.local-address', defaultMessage: 'Adresse locale' },
	copied: { id: 'hosting.local.copied', defaultMessage: 'Adresse copiée' },
	copy: { id: 'hosting.local.copy', defaultMessage: 'Copier l’adresse' },
	tabConsole: { id: 'hosting.tab.console', defaultMessage: 'Console' },
	tabFiles: { id: 'hosting.tab.files', defaultMessage: 'Fichiers' },
	tabPlayers: { id: 'hosting.tab.players', defaultMessage: 'Joueurs' },
	tabContent: { id: 'hosting.tab.content', defaultMessage: 'Mods / Plugins' },
	consoleEmpty: {
		id: 'hosting.console.empty',
		defaultMessage: 'Aucun journal pour le moment.',
	},
	consolePlaceholder: {
		id: 'hosting.console.placeholder',
		defaultMessage: 'Écris une commande, par exemple : list',
	},
	consoleSend: { id: 'hosting.console.send', defaultMessage: 'Envoyer' },
	consoleStopped: {
		id: 'hosting.console.stopped',
		defaultMessage: 'Démarre le serveur pour écrire des commandes.',
	},
	filesEmpty: { id: 'hosting.files.empty', defaultMessage: 'Dossier vide.' },
	filesRoot: { id: 'hosting.files.root', defaultMessage: 'Racine' },
	filesUp: { id: 'hosting.files.up', defaultMessage: 'Dossier parent' },
	filesSave: { id: 'hosting.files.save', defaultMessage: 'Enregistrer' },
	filesSaved: { id: 'hosting.files.saved', defaultMessage: 'Enregistré' },
	filesClose: { id: 'hosting.files.close', defaultMessage: 'Fermer' },
	filesEditHint: {
		id: 'hosting.files.edit-hint',
		defaultMessage: 'Clique sur un fichier texte pour le modifier.',
	},
	playersOnline: { id: 'hosting.players.online', defaultMessage: 'Joueurs en ligne' },
	playersNone: { id: 'hosting.players.none', defaultMessage: 'Aucun joueur en ligne.' },
	playersOps: { id: 'hosting.players.ops', defaultMessage: 'Opérateurs' },
	playersWhitelist: { id: 'hosting.players.whitelist', defaultMessage: 'Liste blanche' },
	playersBanned: { id: 'hosting.players.banned', defaultMessage: 'Bannis' },
	playersEmpty: { id: 'hosting.players.empty', defaultMessage: 'Liste vide.' },
	playersName: { id: 'hosting.players.name', defaultMessage: 'Pseudo du joueur' },
	playersNamePlaceholder: {
		id: 'hosting.players.name-placeholder',
		defaultMessage: 'Ex : Steve',
	},
	playersOp: { id: 'hosting.players.op', defaultMessage: 'Rendre OP' },
	playersDeop: { id: 'hosting.players.deop', defaultMessage: 'Retirer OP' },
	playersKick: { id: 'hosting.players.kick', defaultMessage: 'Expulser' },
	playersBan: { id: 'hosting.players.ban', defaultMessage: 'Bannir' },
	playersPardon: { id: 'hosting.players.pardon', defaultMessage: 'Débannir' },
	playersWhitelistAdd: {
		id: 'hosting.players.whitelist-add',
		defaultMessage: 'Ajouter à la liste blanche',
	},
	playersWhitelistRemove: {
		id: 'hosting.players.whitelist-remove',
		defaultMessage: 'Retirer de la liste blanche',
	},
	playersStoppedHint: {
		id: 'hosting.players.stopped-hint',
		defaultMessage:
			'Certaines actions demandent un serveur démarré. Les listes se mettent à jour après la commande.',
	},
	contentMods: { id: 'hosting.content.mods', defaultMessage: 'Mods installés' },
	contentPlugins: { id: 'hosting.content.plugins', defaultMessage: 'Plugins installés' },
	contentNone: {
		id: 'hosting.content.none',
		defaultMessage:
			'Vanilla n’accepte pas de mods ni de plugins. Choisis Fabric ou Forge pour les mods, ou Paper, Purpur ou Spigot pour les plugins.',
	},
	contentAdd: { id: 'hosting.content.add', defaultMessage: 'Ajouter un fichier .jar' },
	contentEmpty: {
		id: 'hosting.content.empty',
		defaultMessage: 'Aucun fichier pour le moment.',
	},
	contentHint: {
		id: 'hosting.content.hint',
		defaultMessage: 'Redémarre le serveur après un ajout ou une suppression.',
	},
	contentRestartNeeded: {
		id: 'hosting.content.restart-needed',
		defaultMessage: 'Redémarre le serveur pour appliquer les changements.',
	},
})

const breadcrumb = useRootBreadcrumb({
	slot: 'root',
	id: 'hosting',
	label: formatMessage(messages.back),
	to: '/hosting',
	visual: { type: 'icon', component: ServerStackIcon },
})
onMounted(breadcrumb.reset)

const server = ref<HostingServer | null>(null)
const loaded = ref(false)
const error = ref('')
const statusError = ref('')
const busy = ref(false)
const copying = ref(false)
const deleteModal = ref<InstanceType<typeof ConfirmModal> | null>(null)

const tab = ref(0)
const tabs = computed(() => [
	{ label: formatMessage(messages.tabConsole), href: '#console', icon: TerminalSquareIcon },
	{ label: formatMessage(messages.tabFiles), href: '#files', icon: FolderIcon },
	{ label: formatMessage(messages.tabPlayers), href: '#players', icon: UsersIcon },
	{ label: formatMessage(messages.tabContent), href: '#content', icon: PackageIcon },
])

const errorText = computed(() => cleanError(error.value || statusError.value))

async function refreshStatus() {
	if (!serverId.value) return
	try {
		server.value = await hostingStatus(serverId.value)
		statusError.value = ''
	} catch (e) {
		statusError.value = cleanError(e)
	} finally {
		loaded.value = true
	}
}

async function togglePower() {
	if (!server.value) return
	error.value = ''
	busy.value = true
	try {
		server.value = server.value.running
			? await hostingStop(server.value.id)
			: await hostingStart(server.value.id)
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		busy.value = false
	}
}

async function restartServer() {
	if (!server.value?.running || busy.value) return
	error.value = ''
	busy.value = true
	try {
		await hostingStop(server.value.id)
		server.value = await hostingStart(server.value.id)
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		busy.value = false
	}
}

function deleteServer() {
	if (!server.value) return
	deleteModal.value?.show()
}

async function confirmDeleteServer() {
	if (!server.value) return
	busy.value = true
	try {
		await hostingDelete(server.value.id)
		await router.replace('/hosting')
	} catch (e) {
		error.value = cleanError(e)
		busy.value = false
	}
}

async function copyAddress() {
	if (!server.value?.address) return
	try {
		await navigator.clipboard.writeText(server.value.address)
		copying.value = true
		setTimeout(() => (copying.value = false), 2000)
	} catch (e) {
		console.error('clipboard failed', e)
	}
}

/* Console */
const logs = ref<string[]>([])
const command = ref('')
const sending = ref(false)
const logBox = ref<HTMLElement | null>(null)

async function loadLogs() {
	if (!serverId.value) return
	try {
		const next = await hostingLogs(serverId.value)
		if (
			next.length !== logs.value.length ||
			next[next.length - 1] !== logs.value[logs.value.length - 1]
		) {
			logs.value = next
			await nextTick()
			if (logBox.value) logBox.value.scrollTop = logBox.value.scrollHeight
		}
	} catch {
		// server may not be loaded yet
	}
}

async function sendCommand() {
	if (!server.value || !command.value.trim() || sending.value) return
	sending.value = true
	try {
		await hostingCommand(server.value.id, command.value)
		command.value = ''
		await loadLogs()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		sending.value = false
	}
}

/* Files */
const relPath = ref('')
const entries = ref<HostingFileEntry[]>([])
const editingFile = ref<string | null>(null)
const editorContent = ref('')
const savingFile = ref(false)
const savedFile = ref(false)
const confirmPath = ref<string | null>(null)
let confirmPathTimer: ReturnType<typeof setTimeout> | undefined

function askDelete(path: string): boolean {
	if (confirmPath.value !== path) {
		confirmPath.value = path
		clearTimeout(confirmPathTimer)
		confirmPathTimer = setTimeout(() => (confirmPath.value = null), 4000)
		return false
	}
	confirmPath.value = null
	clearTimeout(confirmPathTimer)
	return true
}

async function loadFiles() {
	if (!serverId.value) return
	try {
		entries.value = await hostingFiles(serverId.value, relPath.value)
	} catch (e) {
		error.value = cleanError(e)
	}
}

async function openFolder(name: string) {
	relPath.value = relPath.value ? `${relPath.value}/${name}` : name
	editingFile.value = null
	await loadFiles()
}

async function goUp() {
	const parts = relPath.value.split('/').filter(Boolean)
	parts.pop()
	relPath.value = parts.join('/')
	await loadFiles()
}

async function openEntry(entry: HostingFileEntry) {
	if (entry.is_dir) {
		await openFolder(entry.name)
		return
	}
	const path = relPath.value ? `${relPath.value}/${entry.name}` : entry.name
	try {
		const content = await hostingReadFile(serverId.value, path)
		editingFile.value = path
		editorContent.value = content
		savedFile.value = false
	} catch (e) {
		error.value = cleanError(e)
	}
}

async function saveFile() {
	if (!editingFile.value) return
	savingFile.value = true
	try {
		await hostingWriteFile(serverId.value, editingFile.value, editorContent.value)
		savedFile.value = true
		setTimeout(() => (savedFile.value = false), 2000)
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		savingFile.value = false
	}
}

async function deleteEntry(entry: HostingFileEntry) {
	const path = relPath.value ? `${relPath.value}/${entry.name}` : entry.name
	if (!askDelete(`file:${path}`)) return
	try {
		await hostingDeletePath(serverId.value, path)
		if (editingFile.value === path) editingFile.value = null
		await loadFiles()
	} catch (e) {
		error.value = cleanError(e)
	}
}

/* Players */
const players = ref<HostingPlayers>({ online: [], ops: [], whitelist: [], banned: [] })
const playerName = ref('')
const playerBusy = ref(false)

async function loadPlayers() {
	if (!serverId.value) return
	try {
		players.value = await hostingPlayers(serverId.value)
	} catch (e) {
		error.value = cleanError(e)
	}
}

async function runPlayerCommand(cmd: string) {
	if (!server.value || !cmd.trim() || playerBusy.value) return
	error.value = ''
	playerBusy.value = true
	try {
		await hostingCommand(server.value.id, cmd)
		await new Promise((resolve) => setTimeout(resolve, 600))
		await loadPlayers()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		playerBusy.value = false
	}
}

async function sendPlayerCommand(cmd: (name: string) => string) {
	const name = playerName.value.trim()
	if (!name) return
	await runPlayerCommand(cmd(name))
	playerName.value = ''
}

/* Content */
const content = ref<HostingContent>({ kind: null, dir: null, files: [] })
const contentBusy = ref(false)
const contentRestartNeeded = ref(false)

async function loadContent() {
	if (!serverId.value) return
	try {
		content.value = await hostingContent(serverId.value)
	} catch (e) {
		error.value = cleanError(e)
	}
}

async function addContent() {
	if (!serverId.value || contentBusy.value) return
	error.value = ''
	try {
		const selected = await open({
			multiple: false,
			filters: [{ name: 'Jar', extensions: ['jar'] }],
		})
		if (!selected || Array.isArray(selected)) return
		contentBusy.value = true
		await hostingAddContent(serverId.value, selected)
		contentRestartNeeded.value = true
		await loadContent()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		contentBusy.value = false
	}
}

async function removeContent(entry: HostingFileEntry) {
	if (!content.value.dir) return
	if (!askDelete(`content:${entry.name}`)) return
	try {
		await hostingDeletePath(serverId.value, `${content.value.dir}/${entry.name}`)
		contentRestartNeeded.value = true
		await loadContent()
	} catch (e) {
		error.value = cleanError(e)
	}
}

const contentTitle = computed(() => {
	if (content.value.kind === 'mods') return formatMessage(messages.contentMods)
	if (content.value.kind === 'plugins') return formatMessage(messages.contentPlugins)
	return ''
})

let statusTimer: ReturnType<typeof setInterval> | undefined
let logsTimer: ReturnType<typeof setInterval> | undefined

watch(tab, (value) => {
	if (value === 1) void loadFiles()
	if (value === 2) void loadPlayers()
	if (value === 3) void loadContent()
})

watch(
	() => server.value?.running,
	(running) => {
		if (running && tab.value === 2) void loadPlayers()
	},
)

onMounted(async () => {
	await refreshStatus()
	await loadLogs()
	statusTimer = setInterval(refreshStatus, 3000)
	logsTimer = setInterval(loadLogs, 1500)
})

onUnmounted(() => {
	clearInterval(statusTimer)
	clearInterval(logsTimer)
	clearTimeout(confirmPathTimer)
})
</script>

<template>
	<ConfirmModal
		ref="deleteModal"
		:title="formatMessage(messages.deleteTitle)"
		:description="formatMessage(messages.deleteDescription, { name: server?.name ?? '' })"
		:proceed-label="formatMessage(commonMessages.deleteLabel)"
		@proceed="confirmDeleteServer"
	/>
	<div class="box-border h-full overflow-y-auto p-6">
		<div v-if="!loaded" class="flex items-center justify-center gap-2 p-10 text-secondary">
			<SpinnerIcon class="animate-spin" />
			{{ formatMessage(messages.loading) }}
		</div>

		<div v-else-if="!server" class="mx-auto flex max-w-3xl flex-col gap-4">
			<Button type="base" class="w-fit" @click="router.push('/hosting')">
				<ArrowLeftIcon />
				{{ formatMessage(messages.back) }}
			</Button>
			<Admonition type="warning">{{ errorText || formatMessage(messages.notFound) }}</Admonition>
		</div>

		<div v-else class="mx-auto flex max-w-5xl flex-col gap-5">
			<div class="flex flex-wrap items-start justify-between gap-4">
				<div class="flex min-w-0 items-center gap-3">
					<IconButton
						type="base"
						:label="formatMessage(messages.back)"
						@click="router.push('/hosting')"
					>
						<ArrowLeftIcon />
					</IconButton>
					<div class="flex size-12 shrink-0 items-center justify-center rounded-2xl bg-button-bg">
						<ServerStackIcon class="size-7 text-brand" />
					</div>
					<div class="min-w-0">
						<div class="flex items-center gap-2">
							<h1 class="m-0 truncate text-2xl font-extrabold text-contrast">
								{{ server.name }}
							</h1>
							<span
								class="flex shrink-0 items-center gap-1.5 rounded-full bg-surface-4 px-2.5 py-1 text-xs font-semibold"
								:class="server.running ? 'text-green' : 'text-secondary'"
							>
								<span
									class="size-2 rounded-full"
									:class="server.running ? 'bg-green' : 'bg-secondary'"
								/>
								{{ formatMessage(server.running ? messages.online : messages.offline) }}
							</span>
						</div>
						<p class="m-0 text-sm capitalize text-secondary">
							{{ server.software }} · {{ server.mc_version }}
						</p>
					</div>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<Button
						v-if="!server.running"
						type="colored"
						color="brand"
						:disabled="busy"
						:loading="busy"
						@click="togglePower"
					>
						<PlayIcon v-if="!busy" />
						{{ formatMessage(busy ? messages.starting : messages.start) }}
					</Button>
					<Button v-else type="base" :disabled="busy" @click="togglePower">
						<SpinnerIcon v-if="busy" class="animate-spin" />
						<StopCircleIcon v-else />
						{{ formatMessage(messages.stop) }}
					</Button>
					<Button v-if="server.running" type="base" :disabled="busy" @click="restartServer">
						<RefreshCwIcon />
						{{ formatMessage(messages.restart) }}
					</Button>
					<IconButton
						type="quiet"
						color="red"
						:label="formatMessage(messages.remove)"
						:disabled="busy"
						@click="deleteServer"
					>
						<TrashIcon />
					</IconButton>
				</div>
			</div>

			<Admonition v-if="errorText" type="critical" class="shadow-none">
				{{ errorText }}
			</Admonition>

			<div class="grid gap-3 sm:grid-cols-2">
				<div class="rounded-2xl border border-surface-4 bg-bg-raised p-4 shadow-card">
					<div class="text-xs font-semibold uppercase tracking-wide text-secondary">
						{{ formatMessage(messages.address) }}
					</div>
					<div v-if="server.address" class="mt-2 flex items-center justify-between gap-2">
						<code class="min-w-0 select-all break-all font-mono text-base text-contrast">
							{{ server.address }}
						</code>
						<Button type="outlined" size="sm" @click="copyAddress">
							<CheckIcon v-if="copying" class="text-green" />
							<CopyIcon v-else />
							{{ formatMessage(copying ? messages.copied : messages.copy) }}
						</Button>
					</div>
					<div v-else-if="server.tunnel_error" class="mt-2 text-sm text-red">
						{{ server.tunnel_error }}
					</div>
					<div
						v-else-if="server.running"
						class="mt-2 flex items-center gap-2 text-sm text-secondary"
					>
						<SpinnerIcon class="size-4 animate-spin" />
						{{ formatMessage(messages.connecting) }}
					</div>
					<div v-else class="mt-2 text-sm text-secondary">
						{{ formatMessage(messages.offline) }}
					</div>
				</div>
				<div class="rounded-2xl border border-surface-4 bg-bg-raised p-4 shadow-card">
					<div class="text-xs font-semibold uppercase tracking-wide text-secondary">
						{{ formatMessage(messages.localAddress) }}
					</div>
					<code class="mt-2 block select-all font-mono text-base text-contrast">
						localhost:{{ server.port }}
					</code>
				</div>
			</div>

			<NavTabs
				:links="tabs"
				mode="local"
				:active-index="tab"
				class="w-fit max-w-full overflow-x-auto"
				@tab-click="(index: number) => (tab = index)"
			/>

			<!-- Console -->
			<div v-if="tab === 0" class="flex flex-col gap-3">
				<div
					ref="logBox"
					class="h-[26rem] overflow-y-auto rounded-2xl border border-surface-4 bg-surface-2 -2 p-4 font-mono text-xs leading-5 text-secondary shadow-card"
				>
					<div v-if="!logs.length">{{ formatMessage(messages.consoleEmpty) }}</div>
					<div v-for="(line, index) in logs" :key="index" class="whitespace-pre-wrap break-all">
						{{ line }}
					</div>
				</div>
				<div v-if="server.running" class="flex items-center gap-2">
					<Input
						v-model="command"
						class="flex-1"
						:placeholder="formatMessage(messages.consolePlaceholder)"
						autocomplete="off"
						@keydown.enter.prevent="sendCommand"
					/>
					<Button
						type="colored"
						color="brand"
						:disabled="!command.trim() || sending"
						:loading="sending"
						@click="sendCommand"
					>
						{{ formatMessage(messages.consoleSend) }}
					</Button>
				</div>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.consoleStopped) }}
				</p>
			</div>

			<!-- Files -->
			<div v-else-if="tab === 1" class="flex flex-col gap-3">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="flex items-center gap-1 text-sm text-secondary">
						<button
							type="button"
							class="cursor-pointer rounded-lg px-2 py-1 font-semibold text-contrast transition-colors hover:bg-button-bg"
							@click="((relPath = ''), (editingFile = null), loadFiles())"
						>
							{{ formatMessage(messages.filesRoot) }}
						</button>
						<template v-for="(part, index) in relPath.split('/').filter(Boolean)" :key="index">
							<span>/</span>
							<span class="px-1 font-semibold text-contrast">{{ part }}</span>
						</template>
					</div>
					<Button type="outlined" size="sm" @click="loadFiles">
						<RefreshCwIcon />
						{{ formatMessage(messages.filesRoot) }} · refresh
					</Button>
				</div>

				<div class="overflow-hidden rounded-2xl border border-surface-4 bg-bg-raised shadow-card">
					<button
						v-if="relPath"
						type="button"
						class="flex w-full cursor-pointer items-center gap-2 border-0 border-b border-surface-4 bg-transparent px-4 py-2.5 text-left text-sm font-medium text-secondary transition-colors hover:bg-button-bg"
						@click="goUp"
					>
						<FolderIcon class="size-4" />
						{{ formatMessage(messages.filesUp) }}
					</button>
					<div v-if="!entries.length" class="p-6 text-center text-sm text-secondary">
						{{ formatMessage(messages.filesEmpty) }}
					</div>
					<div
						v-for="entry in entries"
						:key="entry.name"
						class="flex items-center gap-3 border-0 border-b border-surface-4 px-4 py-2.5 last:border-b-0 transition-colors hover:bg-button-bg"
					>
						<button
							type="button"
							class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 border-0 bg-transparent p-0 text-left text-contrast"
							@click="openEntry(entry)"
						>
							<FolderIcon v-if="entry.is_dir" class="size-4 shrink-0 text-brand" />
							<FileTextIcon v-else class="size-4 shrink-0 text-secondary" />
							<span class="truncate font-medium" :class="{ 'font-semibold': entry.is_dir }">
								{{ entry.name }}
							</span>
							<span v-if="!entry.is_dir" class="ml-auto shrink-0 text-xs text-secondary">
								{{ formatFileSize(entry.size) }}
							</span>
						</button>
						<IconButton
							type="quiet"
							color="red"
							size="sm"
							:label="
								formatMessage(
									confirmPath === `file:${relPath ? `${relPath}/` : ''}${entry.name}`
										? messages.removeConfirm
										: messages.remove,
								)
							"
							@click="deleteEntry(entry)"
						>
							<TrashIcon class="size-4" />
						</IconButton>
					</div>
				</div>

				<div
					v-if="editingFile"
					class="flex flex-col gap-3 rounded-2xl border border-surface-4 bg-bg-raised p-4 shadow-card"
				>
					<div class="flex items-center justify-between gap-2">
						<code class="truncate font-mono text-sm text-contrast">{{ editingFile }}</code>
						<div class="flex items-center gap-2">
							<Button
								type="colored"
								color="brand"
								size="sm"
								:loading="savingFile"
								@click="saveFile"
							>
								<CheckIcon v-if="savedFile" />
								<SaveIcon v-else />
								{{ formatMessage(savedFile ? messages.filesSaved : messages.filesSave) }}
							</Button>
							<Button type="quiet" size="sm" @click="editingFile = null">
								{{ formatMessage(messages.filesClose) }}
							</Button>
						</div>
					</div>
					<textarea
						v-model="editorContent"
						spellcheck="false"
						class="min-h-[22rem] w-full resize-y rounded-xl border border-surface-4 bg-surface-2 -2 p-3 font-mono text-sm text-contrast outline-none transition-colors focus:border-brand"
					/>
				</div>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.filesEditHint) }}
				</p>
			</div>

			<!-- Players -->
			<div v-else-if="tab === 2" class="flex flex-col gap-4">
				<p class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.playersStoppedHint) }}
				</p>
				<Admonition v-if="errorText" type="critical" class="shadow-none">
					{{ errorText }}
				</Admonition>

				<div class="rounded-2xl border border-surface-4 bg-bg-raised p-4 shadow-card">
					<div class="mb-3 flex items-center gap-2 text-sm font-bold text-contrast">
						<UsersIcon class="size-4 text-brand" />
						{{ formatMessage(messages.playersOnline) }}
						<span
							class="rounded-full bg-surface-4 px-2 py-0.5 text-xs font-semibold text-secondary"
						>
							{{ players.online.length }}
						</span>
					</div>
					<div v-if="!players.online.length" class="text-sm text-secondary">
						{{ formatMessage(messages.playersNone) }}
					</div>
					<div v-for="name in players.online" :key="name" class="flex items-center gap-2 py-1.5">
						<span
							class="flex size-7 items-center justify-center rounded-full bg-button-bg text-xs font-bold text-contrast"
						>
							{{ name.slice(0, 1).toUpperCase() }}
						</span>
						<span class="font-medium text-contrast">{{ name }}</span>
						<div class="ml-auto flex items-center gap-2">
							<Button
								type="outlined"
								size="sm"
								:disabled="!server.running"
								@click="runPlayerCommand(`op ${name}`)"
							>
								{{ formatMessage(messages.playersOp) }}
							</Button>
							<Button
								type="outlined"
								size="sm"
								:disabled="!server.running"
								@click="runPlayerCommand(`deop ${name}`)"
							>
								{{ formatMessage(messages.playersDeop) }}
							</Button>
							<Button
								type="outlined"
								color="red"
								size="sm"
								:disabled="!server.running"
								@click="runPlayerCommand(`kick ${name}`)"
							>
								{{ formatMessage(messages.playersKick) }}
							</Button>
						</div>
					</div>
				</div>

				<div class="rounded-2xl border border-surface-4 bg-bg-raised p-4 shadow-card">
					<div class="mb-3 flex flex-wrap items-end gap-2">
						<label class="flex min-w-[12rem] flex-1 flex-col gap-1.5">
							<span class="text-sm font-semibold text-contrast">
								{{ formatMessage(messages.playersName) }}
							</span>
							<Input
								v-model="playerName"
								:placeholder="formatMessage(messages.playersNamePlaceholder)"
								autocomplete="off"
							/>
						</label>
						<Button
							type="outlined"
							size="sm"
							:disabled="!server.running || !playerName.trim()"
							@click="sendPlayerCommand((n) => `whitelist add ${n}`)"
						>
							{{ formatMessage(messages.playersWhitelistAdd) }}
						</Button>
						<Button
							type="outlined"
							size="sm"
							:disabled="!server.running || !playerName.trim()"
							@click="sendPlayerCommand((n) => `op ${n}`)"
						>
							{{ formatMessage(messages.playersOp) }}
						</Button>
						<Button
							type="outlined"
							color="red"
							size="sm"
							:disabled="!server.running || !playerName.trim()"
							@click="sendPlayerCommand((n) => `ban ${n}`)"
						>
							{{ formatMessage(messages.playersBan) }}
						</Button>
					</div>

					<div class="grid gap-4 md:grid-cols-3">
						<div>
							<div class="mb-2 text-sm font-bold text-contrast">
								{{ formatMessage(messages.playersOps) }}
							</div>
							<div v-if="!players.ops.length" class="text-sm text-secondary">
								{{ formatMessage(messages.playersEmpty) }}
							</div>
							<div
								v-for="player in players.ops"
								:key="player.name"
								class="flex items-center justify-between gap-2 py-1"
							>
								<span class="truncate text-sm font-medium text-contrast">{{ player.name }}</span>
								<Button
									type="quiet"
									size="xs"
									:disabled="!server.running"
									@click="runPlayerCommand(`deop ${player.name}`)"
								>
									{{ formatMessage(messages.playersDeop) }}
								</Button>
							</div>
						</div>
						<div>
							<div class="mb-2 text-sm font-bold text-contrast">
								{{ formatMessage(messages.playersWhitelist) }}
							</div>
							<div v-if="!players.whitelist.length" class="text-sm text-secondary">
								{{ formatMessage(messages.playersEmpty) }}
							</div>
							<div
								v-for="player in players.whitelist"
								:key="player.name"
								class="flex items-center justify-between gap-2 py-1"
							>
								<span class="truncate text-sm font-medium text-contrast">{{ player.name }}</span>
								<Button
									type="quiet"
									size="xs"
									:disabled="!server.running"
									@click="runPlayerCommand(`whitelist remove ${player.name}`)"
								>
									{{ formatMessage(messages.playersWhitelistRemove) }}
								</Button>
							</div>
						</div>
						<div>
							<div class="mb-2 text-sm font-bold text-contrast">
								{{ formatMessage(messages.playersBanned) }}
							</div>
							<div v-if="!players.banned.length" class="text-sm text-secondary">
								{{ formatMessage(messages.playersEmpty) }}
							</div>
							<div
								v-for="player in players.banned"
								:key="player.name"
								class="flex items-center justify-between gap-2 py-1"
							>
								<span class="truncate text-sm font-medium text-contrast">{{ player.name }}</span>
								<Button
									type="quiet"
									size="xs"
									:disabled="!server.running"
									@click="runPlayerCommand(`pardon ${player.name}`)"
								>
									{{ formatMessage(messages.playersPardon) }}
								</Button>
							</div>
						</div>
					</div>
				</div>
			</div>

			<!-- Mods / Plugins -->
			<div v-else class="flex flex-col gap-3">
				<div
					v-if="!content.kind"
					class="rounded-2xl border border-surface-4 bg-bg-raised p-6 shadow-card"
				>
					<Admonition type="info" class="shadow-none">
						{{ formatMessage(messages.contentNone) }}
					</Admonition>
				</div>
				<template v-else>
					<div class="flex flex-wrap items-center justify-between gap-3">
						<div>
							<h2 class="m-0 text-lg font-bold text-contrast">{{ contentTitle }}</h2>
							<p class="m-0 text-sm text-secondary">
								{{ formatMessage(messages.contentHint) }}
							</p>
						</div>
						<Button type="colored" color="brand" :loading="contentBusy" @click="addContent">
							<UploadIcon />
							{{ formatMessage(messages.contentAdd) }}
						</Button>
					</div>

					<Admonition v-if="contentRestartNeeded" type="warning" class="shadow-none">
						{{ formatMessage(messages.contentRestartNeeded) }}
					</Admonition>

					<div class="overflow-hidden rounded-2xl border border-surface-4 bg-bg-raised shadow-card">
						<div v-if="!content.files.length" class="p-6 text-center text-sm text-secondary">
							{{ formatMessage(messages.contentEmpty) }}
						</div>
						<div
							v-for="entry in content.files"
							:key="entry.name"
							class="flex items-center gap-3 border-0 border-b border-surface-4 px-4 py-3 last:border-b-0 transition-colors hover:bg-button-bg"
						>
							<PackageIcon class="size-4 shrink-0 text-brand" />
							<span class="min-w-0 flex-1 truncate font-medium text-contrast">
								{{ entry.name }}
							</span>
							<span class="shrink-0 text-xs text-secondary">
								{{ formatFileSize(entry.size) }}
							</span>
							<IconButton
								type="quiet"
								color="red"
								size="sm"
								:label="
									formatMessage(
										confirmPath === `content:${entry.name}`
											? messages.removeConfirm
											: messages.remove,
									)
								"
								@click="removeContent(entry)"
							>
								<TrashIcon class="size-4" />
							</IconButton>
						</div>
					</div>
				</template>
			</div>
		</div>
	</div>
</template>
