<script setup lang="ts">
import {
	ArrowLeftIcon,
	CheckIcon,
	CopyIcon,
	DownloadIcon,
	FilePlusIcon,
	FileTextIcon,
	FolderIcon,
	PackageIcon,
	PencilIcon,
	PlayIcon,
	RefreshCwIcon,
	SaveIcon,
	SearchIcon,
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
	NewModal,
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
	hostingCreateDir,
	hostingCreateFile,
	hostingDelete,
	hostingDeletePath,
	type HostingFileEntry,
	hostingFiles,
	hostingInstallProject,
	hostingLogs,
	type HostingPlayers,
	hostingPlayers,
	hostingReadFile,
	hostingRenamePath,
	hostingRetryTunnel,
	type HostingSearchHit,
	hostingSearchProjects,
	type HostingServer,
	hostingStart,
	hostingStatus,
	hostingStop,
	hostingUploadFile,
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
	tunnelRetry: { id: 'hosting.local.tunnel-retry', defaultMessage: 'Réessayer le tunnel' },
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
	filesRefresh: { id: 'hosting.files.refresh', defaultMessage: 'Actualiser' },
	filesNewFolder: { id: 'hosting.files.new-folder', defaultMessage: 'Nouveau dossier' },
	filesNewFile: { id: 'hosting.files.new-file', defaultMessage: 'Nouveau fichier' },
	filesUpload: { id: 'hosting.files.upload', defaultMessage: 'Importer un fichier' },
	filesUploading: { id: 'hosting.files.uploading', defaultMessage: 'Import en cours...' },
	filesRename: { id: 'hosting.files.rename', defaultMessage: 'Renommer' },
	filesCreate: { id: 'hosting.files.create', defaultMessage: 'Créer' },
	filesCancel: { id: 'hosting.files.cancel', defaultMessage: 'Annuler' },
	filesName: { id: 'hosting.files.name', defaultMessage: 'Nom' },
	filesNamePlaceholderFile: {
		id: 'hosting.files.name-placeholder-file',
		defaultMessage: 'ex. config.yml',
	},
	filesNamePlaceholderFolder: {
		id: 'hosting.files.name-placeholder-folder',
		defaultMessage: 'ex. plugins',
	},
	filesNameRequired: {
		id: 'hosting.files.name-required',
		defaultMessage: 'Le nom est obligatoire.',
	},
	filesNameInvalid: {
		id: 'hosting.files.name-invalid',
		defaultMessage: 'Le nom contient des caractères interdits.',
	},
	filesDeleteTitle: {
		id: 'hosting.files.delete-title',
		defaultMessage: 'Supprimer cet élément ?',
	},
	filesDeleteDescription: {
		id: 'hosting.files.delete-description',
		defaultMessage: 'Supprime {name} et son contenu. Cette action est définitive.',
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
	contentMods: { id: 'hosting.content.mods', defaultMessage: 'Mods' },
	contentPlugins: { id: 'hosting.content.plugins', defaultMessage: 'Plugins' },
	contentNone: {
		id: 'hosting.content.none',
		defaultMessage:
			'Vanilla n’accepte pas de mods ni de plugins. Choisis Fabric ou Forge pour les mods, ou Paper, Purpur ou Spigot pour les plugins.',
	},
	contentAdd: { id: 'hosting.content.add', defaultMessage: 'Ajouter un fichier local' },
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
	contentInstalled: { id: 'hosting.content.installed', defaultMessage: 'Installés' },
	contentModrinth: { id: 'hosting.content.modrinth', defaultMessage: 'Modrinth' },
	contentSearchHint: {
		id: 'hosting.content.search-hint',
		defaultMessage:
			'Les filtres sont adaptés automatiquement au logiciel et à la version du serveur.',
	},
	contentSearchPlaceholder: {
		id: 'hosting.content.search-placeholder',
		defaultMessage: 'Rechercher sur Modrinth...',
	},
	contentSearch: { id: 'hosting.content.search', defaultMessage: 'Rechercher' },
	contentSearchEmpty: {
		id: 'hosting.content.search-empty',
		defaultMessage: 'Aucun résultat compatible avec ce serveur.',
	},
	contentInstall: { id: 'hosting.content.install', defaultMessage: 'Installer' },
	contentInstalling: { id: 'hosting.content.installing', defaultMessage: 'Installation...' },
	contentDownloads: {
		id: 'hosting.content.downloads',
		defaultMessage: '{count} téléchargements',
	},
	contentBy: { id: 'hosting.content.by', defaultMessage: 'par {author}' },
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
const retryingTunnel = ref(false)
const copying = ref(false)
const deleteModal = ref<InstanceType<typeof ConfirmModal> | null>(null)

const tab = ref(0)
const contentKind = computed<'mods' | 'plugins' | null>(() => {
	const software = server.value?.software
	if (software === 'fabric' || software === 'forge') return 'mods'
	if (software === 'paper' || software === 'purpur' || software === 'spigot') return 'plugins'
	return null
})
const contentTitle = computed(() => {
	if (contentKind.value === 'mods') return formatMessage(messages.contentMods)
	if (contentKind.value === 'plugins') return formatMessage(messages.contentPlugins)
	return ''
})
const contentLoaderLabel = computed(() => {
	switch (server.value?.software) {
		case 'fabric':
			return 'Fabric'
		case 'forge':
			return 'Forge'
		case 'paper':
			return 'Paper'
		case 'purpur':
			return 'Purpur'
		case 'spigot':
			return 'Spigot'
		default:
			return ''
	}
})
const contentTabLabel = computed(() => contentTitle.value || formatMessage(messages.tabContent))
const tabs = computed(() => [
	{ label: formatMessage(messages.tabConsole), href: '#console', icon: TerminalSquareIcon },
	{ label: formatMessage(messages.tabFiles), href: '#files', icon: FolderIcon },
	{ label: formatMessage(messages.tabPlayers), href: '#players', icon: UsersIcon },
	{ label: contentTabLabel.value, href: '#content', icon: PackageIcon },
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

async function retryTunnel() {
	if (!server.value?.running || retryingTunnel.value) return
	error.value = ''
	retryingTunnel.value = true
	try {
		server.value = await hostingRetryTunnel(server.value.id)
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		retryingTunnel.value = false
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
const filesBusy = ref(false)
const fileDeleteModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const fileToDelete = ref<HostingFileEntry | null>(null)
const itemModal = ref<InstanceType<typeof NewModal> | null>(null)
const itemModalMode = ref<'file' | 'folder' | 'rename'>('file')
const itemName = ref('')
const itemModalError = ref('')
const itemBusy = ref(false)
const renameTarget = ref<HostingFileEntry | null>(null)
const confirmPath = ref<string | null>(null)
let confirmPathTimer: ReturnType<typeof setTimeout> | undefined

const pathSegments = computed(() => relPath.value.split('/').filter(Boolean))
const itemModalTitle = computed(() => {
	if (itemModalMode.value === 'folder') return formatMessage(messages.filesNewFolder)
	if (itemModalMode.value === 'file') return formatMessage(messages.filesNewFile)
	return formatMessage(messages.filesRename)
})
const itemModalPlaceholder = computed(() =>
	itemModalMode.value === 'folder'
		? formatMessage(messages.filesNamePlaceholderFolder)
		: formatMessage(messages.filesNamePlaceholderFile),
)
const itemModalActionLabel = computed(() =>
	formatMessage(itemModalMode.value === 'rename' ? messages.filesRename : messages.filesCreate),
)

function joinPath(base: string, name: string): string {
	return base ? `${base}/${name}` : name
}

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
	relPath.value = joinPath(relPath.value, name)
	editingFile.value = null
	await loadFiles()
}

async function navigateToPath(index: number) {
	relPath.value = index < 0 ? '' : pathSegments.value.slice(0, index + 1).join('/')
	editingFile.value = null
	await loadFiles()
}

async function goUp() {
	const parts = [...pathSegments.value]
	parts.pop()
	relPath.value = parts.join('/')
	editingFile.value = null
	await loadFiles()
}

async function openEntry(entry: HostingFileEntry) {
	if (entry.is_dir) {
		await openFolder(entry.name)
		return
	}
	const path = joinPath(relPath.value, entry.name)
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

function openCreateItem(mode: 'file' | 'folder') {
	itemModalMode.value = mode
	renameTarget.value = null
	itemName.value = ''
	itemModalError.value = ''
	itemModal.value?.show()
}

function openRename(entry: HostingFileEntry) {
	itemModalMode.value = 'rename'
	renameTarget.value = entry
	itemName.value = entry.name
	itemModalError.value = ''
	itemModal.value?.show()
}

function validateItemName(name: string): string {
	if (!name) return formatMessage(messages.filesNameRequired)
	if (name === '.' || name === '..' || /[<>:"/\\|?*]/.test(name)) {
		return formatMessage(messages.filesNameInvalid)
	}
	return ''
}

async function submitItemModal() {
	if (!serverId.value || itemBusy.value) return
	const name = itemName.value.trim()
	const validation = validateItemName(name)
	if (validation) {
		itemModalError.value = validation
		return
	}
	itemBusy.value = true
	itemModalError.value = ''
	try {
		if (itemModalMode.value === 'file') {
			await hostingCreateFile(serverId.value, joinPath(relPath.value, name))
		} else if (itemModalMode.value === 'folder') {
			await hostingCreateDir(serverId.value, joinPath(relPath.value, name))
		} else if (renameTarget.value) {
			const previousName = renameTarget.value.name
			if (name === previousName) {
				itemModal.value?.hide()
				return
			}
			const oldPath = joinPath(relPath.value, previousName)
			const newPath = joinPath(relPath.value, name)
			await hostingRenamePath(serverId.value, oldPath, newPath)
			if (editingFile.value === oldPath) {
				editingFile.value = newPath
			} else if (editingFile.value?.startsWith(`${oldPath}/`)) {
				editingFile.value = `${newPath}${editingFile.value.slice(oldPath.length)}`
			}
		}
		itemModal.value?.hide()
		await loadFiles()
	} catch (e) {
		itemModalError.value = cleanError(e)
	} finally {
		itemBusy.value = false
	}
}

function proposeDeleteEntry(entry: HostingFileEntry) {
	fileToDelete.value = entry
	fileDeleteModal.value?.show()
}

async function confirmDeleteEntry() {
	const entry = fileToDelete.value
	if (!entry || !serverId.value) return
	fileToDelete.value = null
	const path = joinPath(relPath.value, entry.name)
	try {
		await hostingDeletePath(serverId.value, path)
		if (editingFile.value === path || editingFile.value?.startsWith(`${path}/`)) {
			editingFile.value = null
		}
		await loadFiles()
	} catch (e) {
		error.value = cleanError(e)
	}
}

async function uploadFiles() {
	if (!serverId.value || filesBusy.value) return
	error.value = ''
	try {
		const selected = await open({ multiple: true })
		if (!selected) return
		const sources = Array.isArray(selected) ? selected : [selected]
		if (!sources.length) return
		filesBusy.value = true
		for (const sourcePath of sources) {
			const name = sourcePath.split(/[\\/]/).pop()
			if (!name) continue
			await hostingUploadFile(serverId.value, joinPath(relPath.value, name), sourcePath)
		}
		await loadFiles()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		filesBusy.value = false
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
const searchQuery = ref('')
const searchResults = ref<HostingSearchHit[]>([])
const searchLoading = ref(false)
const searchError = ref('')
const installingProjectId = ref<string | null>(null)
let contentSearchInitialized = false
let searchTimer: ReturnType<typeof setTimeout> | undefined
let searchRequest = 0

async function loadContent() {
	if (!serverId.value) return
	try {
		content.value = await hostingContent(serverId.value)
	} catch (e) {
		error.value = cleanError(e)
	}
}

async function searchProjects() {
	if (!serverId.value || !contentKind.value) return
	const request = ++searchRequest
	searchLoading.value = true
	searchError.value = ''
	try {
		const results = await hostingSearchProjects(serverId.value, searchQuery.value)
		if (request !== searchRequest) return
		searchResults.value = results
	} catch (e) {
		if (request !== searchRequest) return
		searchError.value = cleanError(e)
		searchResults.value = []
	} finally {
		if (request === searchRequest) searchLoading.value = false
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

async function installContent(hit: HostingSearchHit) {
	if (!serverId.value || installingProjectId.value || !contentKind.value) return
	error.value = ''
	installingProjectId.value = hit.project_id
	try {
		const contentType = contentKind.value === 'mods' ? 'mod' : 'plugin'
		await hostingInstallProject(serverId.value, hit.project_id, contentType)
		contentRestartNeeded.value = true
		await loadContent()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		installingProjectId.value = null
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

let statusTimer: ReturnType<typeof setInterval> | undefined
let logsTimer: ReturnType<typeof setInterval> | undefined

watch(tab, (value) => {
	if (value === 1) void loadFiles()
	if (value === 2) void loadPlayers()
	if (value === 3) {
		void loadContent()
		if (!contentSearchInitialized) {
			contentSearchInitialized = true
			void searchProjects()
		}
	}
})

watch(searchQuery, () => {
	if (tab.value !== 3 || !contentKind.value) return
	clearTimeout(searchTimer)
	searchTimer = setTimeout(() => void searchProjects(), 350)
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
	clearTimeout(searchTimer)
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
	<ConfirmModal
		ref="fileDeleteModal"
		:title="formatMessage(messages.filesDeleteTitle)"
		:description="
			formatMessage(messages.filesDeleteDescription, { name: fileToDelete?.name ?? '' })
		"
		:proceed-label="formatMessage(commonMessages.deleteLabel)"
		@proceed="confirmDeleteEntry"
	/>
	<NewModal ref="itemModal" :header="itemModalTitle" max-width="440px">
		<div class="flex flex-col gap-3">
			<label class="flex flex-col gap-1.5">
				<span class="font-semibold text-contrast">{{ formatMessage(messages.filesName) }}</span>
				<Input
					v-model="itemName"
					:placeholder="itemModalPlaceholder"
					maxlength="120"
					autocomplete="off"
					@keydown.enter.prevent="submitItemModal"
				/>
			</label>
			<p v-if="itemModalError" class="m-0 text-sm text-red">{{ itemModalError }}</p>
		</div>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="quiet" @click="itemModal?.hide()">
					{{ formatMessage(messages.filesCancel) }}
				</Button>
				<Button type="colored" color="brand" :loading="itemBusy" @click="submitItemModal">
					{{ itemModalActionLabel }}
				</Button>
			</div>
		</template>
	</NewModal>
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
					<img
						v-if="server.icon"
						:src="server.icon"
						alt=""
						class="size-12 shrink-0 rounded-2xl bg-button-bg object-cover"
					/>
					<div
						v-else
						class="flex size-12 shrink-0 items-center justify-center rounded-2xl bg-button-bg"
					>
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
					<div
						v-else-if="server.tunnel_error"
						class="mt-2 flex flex-wrap items-center justify-between gap-2 text-sm text-red"
					>
						<span class="min-w-0 flex-1 break-words">{{ server.tunnel_error }}</span>
						<Button type="outlined" size="sm" :loading="retryingTunnel" @click="retryTunnel">
							{{ formatMessage(messages.tunnelRetry) }}
						</Button>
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
					<div class="flex min-w-0 flex-wrap items-center gap-1 text-sm text-secondary">
						<button
							type="button"
							class="cursor-pointer rounded-lg px-2 py-1 font-semibold text-contrast transition-colors hover:bg-button-bg"
							@click="navigateToPath(-1)"
						>
							{{ formatMessage(messages.filesRoot) }}
						</button>
						<template v-for="(part, index) in pathSegments" :key="index">
							<span>/</span>
							<button
								type="button"
								class="cursor-pointer rounded-lg px-2 py-1 font-semibold text-contrast transition-colors hover:bg-button-bg"
								@click="navigateToPath(index)"
							>
								{{ part }}
							</button>
						</template>
					</div>
					<div class="flex flex-wrap items-center gap-2">
						<Button type="outlined" size="sm" @click="loadFiles">
							<RefreshCwIcon />
							{{ formatMessage(messages.filesRefresh) }}
						</Button>
						<Button
							type="outlined"
							size="sm"
							:disabled="filesBusy"
							@click="openCreateItem('folder')"
						>
							<FolderIcon />
							{{ formatMessage(messages.filesNewFolder) }}
						</Button>
						<Button type="outlined" size="sm" :disabled="filesBusy" @click="openCreateItem('file')">
							<FilePlusIcon />
							{{ formatMessage(messages.filesNewFile) }}
						</Button>
						<Button
							type="colored"
							color="brand"
							size="sm"
							:loading="filesBusy"
							@click="uploadFiles"
						>
							<UploadIcon v-if="!filesBusy" />
							{{ formatMessage(filesBusy ? messages.filesUploading : messages.filesUpload) }}
						</Button>
					</div>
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
							size="sm"
							:label="formatMessage(messages.filesRename)"
							@click="openRename(entry)"
						>
							<PencilIcon class="size-4" />
						</IconButton>
						<IconButton
							type="quiet"
							color="red"
							size="sm"
							:label="formatMessage(messages.remove)"
							@click="proposeDeleteEntry(entry)"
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
			<div v-else class="flex flex-col gap-4">
				<div
					v-if="!contentKind"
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
							<UploadIcon v-if="!contentBusy" />
							{{ formatMessage(messages.contentAdd) }}
						</Button>
					</div>

					<Admonition v-if="contentRestartNeeded" type="warning" class="shadow-none">
						{{ formatMessage(messages.contentRestartNeeded) }}
					</Admonition>

					<div
						class="flex flex-col gap-3 rounded-2xl border border-surface-4 bg-bg-raised p-4 shadow-card"
					>
						<div class="flex items-center gap-2">
							<SearchIcon class="size-4 text-brand" />
							<h3 class="m-0 text-base font-bold text-contrast">
								{{ formatMessage(messages.contentModrinth) }}
							</h3>
						</div>
						<p class="m-0 text-xs text-secondary">
							{{ formatMessage(messages.contentSearchHint) }}
						</p>
						<div class="flex flex-wrap gap-2">
							<span
								class="rounded-full bg-surface-4 px-2.5 py-1 text-xs font-semibold text-contrast"
							>
								{{ contentTitle }}
							</span>
							<span
								class="rounded-full bg-surface-4 px-2.5 py-1 text-xs font-semibold text-contrast"
							>
								Minecraft {{ server.mc_version }}
							</span>
							<span
								v-if="contentLoaderLabel"
								class="rounded-full bg-surface-4 px-2.5 py-1 text-xs font-semibold text-contrast"
							>
								{{ contentLoaderLabel }}
							</span>
						</div>
						<div class="flex flex-wrap gap-2">
							<Input
								v-model="searchQuery"
								class="min-w-[12rem] flex-1"
								:placeholder="formatMessage(messages.contentSearchPlaceholder)"
								autocomplete="off"
								@keydown.enter.prevent="searchProjects"
							/>
							<Button type="colored" color="brand" :loading="searchLoading" @click="searchProjects">
								<SearchIcon v-if="!searchLoading" />
								{{ formatMessage(messages.contentSearch) }}
							</Button>
						</div>
						<Admonition v-if="searchError" type="critical" class="shadow-none">
							{{ searchError }}
						</Admonition>
						<div
							v-if="searchLoading && !searchResults.length"
							class="flex items-center justify-center gap-2 p-4 text-sm text-secondary"
						>
							<SpinnerIcon class="size-4 animate-spin" />
							{{ formatMessage(messages.contentSearch) }}
						</div>
						<div
							v-else-if="!searchError && !searchResults.length"
							class="rounded-xl bg-surface-2 p-4 text-center text-sm text-secondary"
						>
							{{ formatMessage(messages.contentSearchEmpty) }}
						</div>
						<div
							v-else-if="searchResults.length"
							class="flex flex-col overflow-hidden rounded-xl border border-surface-4"
						>
							<div
								v-for="hit in searchResults"
								:key="hit.project_id"
								class="flex items-center gap-3 border-0 border-b border-surface-4 px-3 py-2.5 last:border-b-0"
							>
								<img
									v-if="hit.icon_url"
									:src="hit.icon_url"
									alt=""
									class="size-9 shrink-0 rounded-lg bg-button-bg object-cover"
								/>
								<div
									v-else
									class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-button-bg"
								>
									<PackageIcon class="size-4 text-brand" />
								</div>
								<div class="min-w-0 flex-1">
									<div class="truncate text-sm font-semibold text-contrast">
										{{ hit.title }}
									</div>
									<div class="line-clamp-2 text-xs text-secondary">
										{{ hit.description }}
									</div>
									<div class="text-[11px] text-secondary">
										<template v-if="hit.author">
											{{ formatMessage(messages.contentBy, { author: hit.author }) }} ·
										</template>
										{{
											formatMessage(messages.contentDownloads, {
												count: hit.downloads.toLocaleString('fr-FR'),
											})
										}}
									</div>
								</div>
								<Button
									type="outlined"
									size="sm"
									:loading="installingProjectId === hit.project_id"
									:disabled="installingProjectId !== null && installingProjectId !== hit.project_id"
									@click="installContent(hit)"
								>
									<DownloadIcon v-if="installingProjectId !== hit.project_id" />
									{{
										formatMessage(
											installingProjectId === hit.project_id
												? messages.contentInstalling
												: messages.contentInstall,
										)
									}}
								</Button>
							</div>
						</div>
					</div>

					<div class="flex flex-col gap-2">
						<h3 class="m-0 text-base font-bold text-contrast">
							{{ formatMessage(messages.contentInstalled) }}
						</h3>
						<div
							class="overflow-hidden rounded-2xl border border-surface-4 bg-bg-raised shadow-card"
						>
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
					</div>
				</template>
			</div>
		</div>
	</div>
</template>
