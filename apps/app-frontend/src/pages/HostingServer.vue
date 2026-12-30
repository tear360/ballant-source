<script setup lang="ts">
import {
	ArrowLeftIcon,
	ArrowUpDownIcon,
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
	SettingsIcon,
	SpinnerIcon,
	StopCircleIcon,
	TerminalSquareIcon,
	TrashIcon,
	UploadIcon,
	UsersIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Avatar,
	Button,
	commonMessages,
	ConfirmModal,
	defineMessages,
	IconButton,
	Input,
	ListToolbar,
	NavTabs,
	NewModal,
	ProjectCard,
	SegmentedControl,
	SelectMenu,
	type SelectMenuOption,
	TabbedModal,
	type TabbedModalTab,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import DeleteServerModal from '@/features/hosting/delete-server-modal.vue'
import MemorySlider from '@/features/java/memory-slider.vue'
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
	HOSTING_DOMAIN,
	hostingInstallProject,
	hostingLogs,
	type HostingPlayers,
	hostingPlayers,
	hostingReadFile,
	hostingRenamePath,
	hostingRetryDomain,
	hostingRetryTunnel,
	type HostingSearchHit,
	hostingSearchProjects,
	type HostingServer,
	hostingSetIcon,
	hostingStart,
	hostingStatus,
	hostingStop,
	hostingUpdateSettings,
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
	online: { id: 'hosting.local.online', defaultMessage: 'En ligne' },
	offline: { id: 'hosting.local.offline', defaultMessage: 'Arrêté' },
	address: { id: 'hosting.local.address', defaultMessage: 'Adresse pour tes amis' },
	connecting: { id: 'hosting.local.connecting', defaultMessage: 'Préparation du tunnel...' },
	tunnelRetry: { id: 'hosting.local.tunnel-retry', defaultMessage: 'Réessayer le tunnel' },
	domainRetry: {
		id: 'hosting.local.domain-retry',
		defaultMessage: 'Mettre à jour le domaine',
	},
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
	filesBack: { id: 'hosting.files.back', defaultMessage: 'Retour' },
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
		defaultMessage: 'Rechercher des {type}...',
	},
	contentSearchEmpty: {
		id: 'hosting.content.search-empty',
		defaultMessage: 'Aucun résultat compatible avec ce serveur.',
	},
	contentInstall: { id: 'hosting.content.install', defaultMessage: 'Installer' },
	contentInstalling: { id: 'hosting.content.installing', defaultMessage: 'Installation...' },
	contentInstalledState: {
		id: 'hosting.content.installed-state',
		defaultMessage: 'Installé',
	},
	contentSortLabel: { id: 'hosting.content.sort-label', defaultMessage: 'Trier par' },
	contentSortRelevance: {
		id: 'hosting.content.sort.relevance',
		defaultMessage: 'Pertinence',
	},
	contentSortDownloads: {
		id: 'hosting.content.sort.downloads',
		defaultMessage: 'Téléchargements',
	},
	settings: { id: 'hosting.settings.button', defaultMessage: 'Paramètres du serveur' },
	settingsTitle: { id: 'hosting.settings.title', defaultMessage: 'Paramètres' },
	settingsTabGeneral: { id: 'hosting.settings.tab.general', defaultMessage: 'Général' },
	settingsTabProperties: { id: 'hosting.settings.tab.properties', defaultMessage: 'Propriétés' },
	settingsIconTitle: { id: 'hosting.settings.icon.title', defaultMessage: 'Icône du serveur' },
	settingsIconDescription: {
		id: 'hosting.settings.icon.description',
		defaultMessage: 'PNG, JPG ou WebP. L’image est redimensionnée en 64 × 64.',
	},
	settingsIconChoose: { id: 'hosting.settings.icon.choose', defaultMessage: 'Choisir une icône' },
	settingsIconChange: { id: 'hosting.settings.icon.change', defaultMessage: 'Changer l’icône' },
	settingsIconRemove: { id: 'hosting.settings.icon.remove', defaultMessage: 'Retirer l’icône' },
	settingsMemoryTitle: { id: 'hosting.settings.memory.title', defaultMessage: 'RAM allouée' },
	settingsMemoryDescription: {
		id: 'hosting.settings.memory.description',
		defaultMessage: 'Mémoire maximale utilisée par le serveur Java (-Xmx).',
	},
	settingsMemoryRestart: {
		id: 'hosting.settings.memory.restart',
		defaultMessage: 'Redémarre le serveur pour appliquer la nouvelle RAM.',
	},
	settingsSubdomainTitle: {
		id: 'hosting.settings.subdomain.title',
		defaultMessage: 'Adresse personnalisée',
	},
	settingsSubdomainDescription: {
		id: 'hosting.settings.subdomain.description',
		defaultMessage: 'Le début de l’adresse de ton serveur : vanille donne vanille.{domain}.',
	},
	settingsSubdomainNoDomain: {
		id: 'hosting.settings.subdomain.no-domain',
		defaultMessage:
			'Configure d’abord ton domaine dans la page Héberger un serveur pour choisir une adresse personnalisée.',
	},
	settingsSave: { id: 'hosting.settings.save', defaultMessage: 'Enregistrer' },
	settingsSaved: { id: 'hosting.settings.saved', defaultMessage: 'Enregistré' },
	propertiesTitle: {
		id: 'hosting.settings.properties.title',
		defaultMessage: 'Propriétés du serveur',
	},
	propertiesDescription: {
		id: 'hosting.settings.properties.description',
		defaultMessage:
			'Modifie server.properties sans éditer le fichier. Redémarre le serveur pour appliquer les changements.',
	},
	propertiesLoading: {
		id: 'hosting.settings.properties.loading',
		defaultMessage: 'Chargement des propriétés...',
	},
	propertiesGeneral: { id: 'hosting.settings.properties.general', defaultMessage: 'Général' },
	propertiesGameplay: { id: 'hosting.settings.properties.gameplay', defaultMessage: 'Gameplay' },
	propertiesWorld: { id: 'hosting.settings.properties.world', defaultMessage: 'Monde et entités' },
	propertiesMotd: {
		id: 'hosting.settings.properties.motd',
		defaultMessage: 'Message du jour (MOTD)',
	},
	propertiesMaxPlayers: {
		id: 'hosting.settings.properties.max-players',
		defaultMessage: 'Joueurs maximum',
	},
	propertiesLevelName: {
		id: 'hosting.settings.properties.level-name',
		defaultMessage: 'Nom du monde',
	},
	propertiesDifficulty: {
		id: 'hosting.settings.properties.difficulty',
		defaultMessage: 'Difficulté',
	},
	propertiesGamemode: {
		id: 'hosting.settings.properties.gamemode',
		defaultMessage: 'Mode de jeu',
	},
	propertiesViewDistance: {
		id: 'hosting.settings.properties.view-distance',
		defaultMessage: 'Distance de vue',
	},
	propertiesSimulationDistance: {
		id: 'hosting.settings.properties.simulation-distance',
		defaultMessage: 'Distance de simulation',
	},
	propertiesSpawnProtection: {
		id: 'hosting.settings.properties.spawn-protection',
		defaultMessage: 'Protection du spawn',
	},
	propertiesOnlineMode: {
		id: 'hosting.settings.properties.online-mode',
		defaultMessage: 'Mode en ligne',
	},
	propertiesPvp: { id: 'hosting.settings.properties.pvp', defaultMessage: 'PvP' },
	propertiesWhiteList: {
		id: 'hosting.settings.properties.white-list',
		defaultMessage: 'Liste blanche',
	},
	propertiesEnforceWhitelist: {
		id: 'hosting.settings.properties.enforce-whitelist',
		defaultMessage: 'Forcer la liste blanche',
	},
	propertiesHardcore: { id: 'hosting.settings.properties.hardcore', defaultMessage: 'Hardcore' },
	propertiesAllowFlight: {
		id: 'hosting.settings.properties.allow-flight',
		defaultMessage: 'Autoriser le vol',
	},
	propertiesEnableCommandBlock: {
		id: 'hosting.settings.properties.enable-command-block',
		defaultMessage: 'Blocs de commande',
	},
	propertiesAllowNether: {
		id: 'hosting.settings.properties.allow-nether',
		defaultMessage: 'Autoriser le Nether',
	},
	propertiesSpawnMonsters: {
		id: 'hosting.settings.properties.spawn-monsters',
		defaultMessage: 'Monstres',
	},
	propertiesSpawnAnimals: {
		id: 'hosting.settings.properties.spawn-animals',
		defaultMessage: 'Animaux',
	},
	propertiesSpawnNpcs: {
		id: 'hosting.settings.properties.spawn-npcs',
		defaultMessage: 'PNJ',
	},
	propertiesGenerateStructures: {
		id: 'hosting.settings.properties.generate-structures',
		defaultMessage: 'Structures',
	},
	difficultyPeaceful: { id: 'hosting.settings.difficulty.peaceful', defaultMessage: 'Paisible' },
	difficultyEasy: { id: 'hosting.settings.difficulty.easy', defaultMessage: 'Facile' },
	difficultyNormal: { id: 'hosting.settings.difficulty.normal', defaultMessage: 'Normale' },
	difficultyHard: { id: 'hosting.settings.difficulty.hard', defaultMessage: 'Difficile' },
	gamemodeSurvival: { id: 'hosting.settings.gamemode.survival', defaultMessage: 'Survie' },
	gamemodeCreative: { id: 'hosting.settings.gamemode.creative', defaultMessage: 'Créatif' },
	gamemodeAdventure: { id: 'hosting.settings.gamemode.adventure', defaultMessage: 'Aventure' },
	gamemodeSpectator: { id: 'hosting.settings.gamemode.spectator', defaultMessage: 'Spectateur' },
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
const retryingDomain = ref(false)
const copying = ref(false)
const deleteModal = ref<InstanceType<typeof DeleteServerModal> | null>(null)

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
	deleteModal.value?.show(server.value.name)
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

const domainAddress = computed(() =>
	server.value?.subdomain ? `${server.value.subdomain}.${HOSTING_DOMAIN}` : null,
)
const displayAddress = computed(
	() => domainAddress.value ?? server.value?.custom_address ?? server.value?.address ?? '',
)

async function retryDomain() {
	if (!server.value || retryingDomain.value) return
	error.value = ''
	retryingDomain.value = true
	try {
		server.value = await hostingRetryDomain(server.value.id)
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		retryingDomain.value = false
	}
}

async function copyAddress() {
	const address = displayAddress.value
	if (!address) return
	try {
		await navigator.clipboard.writeText(address)
		copying.value = true
		setTimeout(() => (copying.value = false), 2000)
	} catch (e) {
		console.error('clipboard failed', e)
	}
}

/* Server settings */
type Difficulty = 'peaceful' | 'easy' | 'normal' | 'hard'
type Gamemode = 'survival' | 'creative' | 'adventure' | 'spectator'
type PropertyLine =
	| { kind: 'raw'; text: string }
	| { kind: 'entry'; key: string; value: string; raw: string }

const settingsModal = ref<InstanceType<typeof TabbedModal> | null>(null)
const settingsError = ref('')
const memoryMb = ref(2048)
const savingMemory = ref(false)
const memorySaved = ref(false)
const subdomain = ref('')
const domainSuffix = HOSTING_DOMAIN
const savingSubdomain = ref(false)
const subdomainSaved = ref(false)
const savingIcon = ref(false)
const propertiesLoading = ref(false)
const propertiesSaving = ref(false)
const propertiesSaved = ref(false)
let propertyLines: PropertyLine[] = []
let propertiesEndsWithNewline = true

const difficultyItems: Difficulty[] = ['peaceful', 'easy', 'normal', 'hard']
const gamemodeItems: Gamemode[] = ['survival', 'creative', 'adventure', 'spectator']

const settingsTabs = computed<TabbedModalTab[]>(() => [
	{ name: messages.settingsTabGeneral, icon: SettingsIcon },
	{ name: messages.settingsTabProperties, icon: FileTextIcon },
])

const propertiesForm = reactive({
	motd: '',
	maxPlayers: '20',
	levelName: 'world',
	difficulty: 'easy' as Difficulty,
	gamemode: 'survival' as Gamemode,
	viewDistance: '10',
	simulationDistance: '10',
	spawnProtection: '16',
	onlineMode: true,
	pvp: true,
	whiteList: false,
	enforceWhitelist: false,
	hardcore: false,
	allowFlight: false,
	enableCommandBlock: false,
	allowNether: true,
	spawnMonsters: true,
	spawnAnimals: true,
	spawnNpcs: true,
	generateStructures: true,
})

watch(memoryMb, () => {
	memorySaved.value = false
})

watch(subdomain, () => {
	subdomainSaved.value = false
})

function formatDifficulty(value: Difficulty): string {
	if (value === 'peaceful') return formatMessage(messages.difficultyPeaceful)
	if (value === 'normal') return formatMessage(messages.difficultyNormal)
	if (value === 'hard') return formatMessage(messages.difficultyHard)
	return formatMessage(messages.difficultyEasy)
}

function formatGamemode(value: Gamemode): string {
	if (value === 'creative') return formatMessage(messages.gamemodeCreative)
	if (value === 'adventure') return formatMessage(messages.gamemodeAdventure)
	if (value === 'spectator') return formatMessage(messages.gamemodeSpectator)
	return formatMessage(messages.gamemodeSurvival)
}

function resetPropertiesForm() {
	propertiesForm.motd = ''
	propertiesForm.maxPlayers = '20'
	propertiesForm.levelName = 'world'
	propertiesForm.difficulty = 'easy'
	propertiesForm.gamemode = 'survival'
	propertiesForm.viewDistance = '10'
	propertiesForm.simulationDistance = '10'
	propertiesForm.spawnProtection = '16'
	propertiesForm.onlineMode = true
	propertiesForm.pvp = true
	propertiesForm.whiteList = false
	propertiesForm.enforceWhitelist = false
	propertiesForm.hardcore = false
	propertiesForm.allowFlight = false
	propertiesForm.enableCommandBlock = false
	propertiesForm.allowNether = true
	propertiesForm.spawnMonsters = true
	propertiesForm.spawnAnimals = true
	propertiesForm.spawnNpcs = true
	propertiesForm.generateStructures = true
}

function parseBoolValue(map: Map<string, string>, key: string, fallback: boolean): boolean {
	const value = map.get(key)
	if (value === undefined) return fallback
	return value.trim().toLowerCase() === 'true'
}

function parseIntText(map: Map<string, string>, key: string, fallback: string): string {
	const value = map.get(key)
	return value !== undefined && /^-?\d+$/.test(value.trim()) ? value.trim() : fallback
}

function parseChoice<T extends string>(
	map: Map<string, string>,
	key: string,
	choices: T[],
	fallback: T,
): T {
	const value = map.get(key)
	return value !== undefined && (choices as string[]).includes(value) ? (value as T) : fallback
}

function loadPropertiesForm(text: string) {
	propertiesEndsWithNewline = text.endsWith('\n')
	const normalized = text.replace(/\r\n/g, '\n').replace(/\r/g, '\n')
	const rawLines = normalized.split('\n')
	if (propertiesEndsWithNewline) rawLines.pop()
	propertyLines = rawLines.map((line) => {
		const trimmed = line.trim()
		if (!trimmed || trimmed.startsWith('#') || trimmed.startsWith('!')) {
			return { kind: 'raw', text: line }
		}
		const index = line.indexOf('=')
		if (index === -1) return { kind: 'raw', text: line }
		const key = line.slice(0, index).trim()
		if (!key) return { kind: 'raw', text: line }
		return { kind: 'entry', key, value: line.slice(index + 1).trim(), raw: line }
	})

	const map = new Map<string, string>()
	for (const line of propertyLines) {
		if (line.kind === 'entry') map.set(line.key, line.value)
	}

	resetPropertiesForm()
	propertiesForm.motd = map.get('motd') ?? ''
	propertiesForm.maxPlayers = parseIntText(map, 'max-players', '20')
	propertiesForm.levelName = map.get('level-name') ?? 'world'
	propertiesForm.difficulty = parseChoice(map, 'difficulty', difficultyItems, 'easy')
	propertiesForm.gamemode = parseChoice(map, 'gamemode', gamemodeItems, 'survival')
	propertiesForm.viewDistance = parseIntText(map, 'view-distance', '10')
	propertiesForm.simulationDistance = parseIntText(map, 'simulation-distance', '10')
	propertiesForm.spawnProtection = parseIntText(map, 'spawn-protection', '16')
	propertiesForm.onlineMode = parseBoolValue(map, 'online-mode', true)
	propertiesForm.pvp = parseBoolValue(map, 'pvp', true)
	propertiesForm.whiteList = parseBoolValue(map, 'white-list', false)
	propertiesForm.enforceWhitelist = parseBoolValue(map, 'enforce-whitelist', false)
	propertiesForm.hardcore = parseBoolValue(map, 'hardcore', false)
	propertiesForm.allowFlight = parseBoolValue(map, 'allow-flight', false)
	propertiesForm.enableCommandBlock = parseBoolValue(map, 'enable-command-block', false)
	propertiesForm.allowNether = parseBoolValue(map, 'allow-nether', true)
	propertiesForm.spawnMonsters = parseBoolValue(map, 'spawn-monsters', true)
	propertiesForm.spawnAnimals = parseBoolValue(map, 'spawn-animals', true)
	propertiesForm.spawnNpcs = parseBoolValue(map, 'spawn-npcs', true)
	propertiesForm.generateStructures = parseBoolValue(map, 'generate-structures', true)
}

function intText(value: string, fallback: number, min: number, max: number): string {
	const parsed = Number.parseInt(value, 10)
	if (!Number.isFinite(parsed)) return String(fallback)
	return String(Math.min(max, Math.max(min, parsed)))
}

function boolText(value: boolean): string {
	return value ? 'true' : 'false'
}

function serializeProperties(): string {
	const updates: Record<string, string> = {
		motd: propertiesForm.motd.replace(/[\r\n]+/g, ' ').trim(),
		'max-players': intText(propertiesForm.maxPlayers, 20, 1, 1000),
		'online-mode': boolText(propertiesForm.onlineMode),
		pvp: boolText(propertiesForm.pvp),
		difficulty: propertiesForm.difficulty,
		gamemode: propertiesForm.gamemode,
		'level-name': propertiesForm.levelName.trim() || 'world',
		'view-distance': intText(propertiesForm.viewDistance, 10, 2, 32),
		'simulation-distance': intText(propertiesForm.simulationDistance, 10, 2, 32),
		'spawn-protection': intText(propertiesForm.spawnProtection, 16, 0, 1000),
		'white-list': boolText(propertiesForm.whiteList),
		'enforce-whitelist': boolText(propertiesForm.enforceWhitelist),
		hardcore: boolText(propertiesForm.hardcore),
		'allow-flight': boolText(propertiesForm.allowFlight),
		'enable-command-block': boolText(propertiesForm.enableCommandBlock),
		'allow-nether': boolText(propertiesForm.allowNether),
		'spawn-monsters': boolText(propertiesForm.spawnMonsters),
		'spawn-animals': boolText(propertiesForm.spawnAnimals),
		'spawn-npcs': boolText(propertiesForm.spawnNpcs),
		'generate-structures': boolText(propertiesForm.generateStructures),
	}

	const seen = new Set<string>()
	const lines = propertyLines.map((line) => {
		if (line.kind === 'raw') return line.text
		if (Object.prototype.hasOwnProperty.call(updates, line.key)) {
			seen.add(line.key)
			return `${line.key}=${updates[line.key]}`
		}
		return line.raw
	})
	for (const [key, value] of Object.entries(updates)) {
		if (!seen.has(key)) lines.push(`${key}=${value}`)
	}
	return `${lines.join('\n')}${propertiesEndsWithNewline || lines.length ? '\n' : ''}`
}

async function loadServerProperties() {
	const current = server.value
	if (!current) return
	propertiesLoading.value = true
	propertiesSaved.value = false
	try {
		const content = await hostingReadFile(current.id, 'server.properties')
		loadPropertiesForm(content)
	} catch (e) {
		settingsError.value = cleanError(e)
	} finally {
		propertiesLoading.value = false
	}
}

async function saveProperties() {
	const current = server.value
	if (!current || propertiesSaving.value) return
	settingsError.value = ''
	propertiesSaving.value = true
	try {
		await hostingWriteFile(current.id, 'server.properties', serializeProperties())
		propertiesSaved.value = true
	} catch (e) {
		settingsError.value = cleanError(e)
	} finally {
		propertiesSaving.value = false
	}
}

async function saveMemory() {
	const current = server.value
	if (!current || savingMemory.value) return
	settingsError.value = ''
	savingMemory.value = true
	try {
		const updated = await hostingUpdateSettings(current.id, memoryMb.value)
		server.value = updated
		memoryMb.value = updated.memory_mb
		memorySaved.value = true
	} catch (e) {
		settingsError.value = cleanError(e)
	} finally {
		savingMemory.value = false
	}
}

async function saveSubdomain() {
	const current = server.value
	if (!current || savingSubdomain.value) return
	settingsError.value = ''
	savingSubdomain.value = true
	try {
		const updated = await hostingUpdateSettings(current.id, current.memory_mb, subdomain.value)
		server.value = updated
		subdomain.value = updated.subdomain ?? ''
		subdomainSaved.value = true
	} catch (e) {
		settingsError.value = cleanError(e)
	} finally {
		savingSubdomain.value = false
	}
}

async function pickServerIcon() {
	const current = server.value
	if (!current || savingIcon.value) return
	const selected = await open({
		multiple: false,
		filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }],
	})
	if (!selected || Array.isArray(selected)) return
	settingsError.value = ''
	savingIcon.value = true
	try {
		server.value = await hostingSetIcon(current.id, selected)
	} catch (e) {
		settingsError.value = cleanError(e)
	} finally {
		savingIcon.value = false
	}
}

async function removeServerIcon() {
	const current = server.value
	if (!current || savingIcon.value || !current.icon) return
	settingsError.value = ''
	savingIcon.value = true
	try {
		server.value = await hostingSetIcon(current.id, null)
	} catch (e) {
		settingsError.value = cleanError(e)
	} finally {
		savingIcon.value = false
	}
}

function openSettings() {
	const current = server.value
	if (!current) return
	settingsError.value = ''
	memoryMb.value = current.memory_mb || 2048
	memorySaved.value = false
	subdomain.value = current.subdomain ?? ''
	subdomainSaved.value = false
	propertiesSaved.value = false
	settingsModal.value?.show()
	void loadServerProperties()
}

function playerHeadUrl(name: string): string {
	return `https://mc-heads.net/avatar/${encodeURIComponent(name)}/64`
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

async function closeEditor() {
	editingFile.value = null
	savedFile.value = false
	await loadFiles()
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
const SEARCH_PAGE_SIZE = 20
const SEARCH_ENVIRONMENTS = [
	'client_or_server',
	'client_or_server_prefers_both',
	'client_and_server',
	'client_only',
	'client_only_server_optional',
	'server_only',
	'server_only_client_optional',
	'singleplayer_only',
	'dedicated_server_only',
] as const
type SearchEnvironment = (typeof SEARCH_ENVIRONMENTS)[number]

const searchQuery = ref('')
const searchSort = ref<'relevance' | 'downloads'>('relevance')
const searchPage = ref(1)
const searchResults = ref<HostingSearchHit[]>([])
const searchTotal = ref(0)
const searchLoading = ref(false)
const searchError = ref('')
const installingProjectId = ref<string | null>(null)
const installedProjectIds = ref<Set<string>>(new Set())
let contentSearchInitialized = false
let searchTimer: ReturnType<typeof setTimeout> | undefined
let searchRequest = 0

const searchPlaceholder = computed(() =>
	formatMessage(messages.contentSearchPlaceholder, { type: contentTitle.value.toLowerCase() }),
)
const searchSortOptions = computed<SelectMenuOption<'relevance' | 'downloads'>[]>(() => [
	{ value: 'relevance', label: formatMessage(messages.contentSortRelevance) },
	{ value: 'downloads', label: formatMessage(messages.contentSortDownloads) },
])
const searchPageCount = computed(() => Math.max(1, Math.ceil(searchTotal.value / SEARCH_PAGE_SIZE)))

function searchHitTags(hit: HostingSearchHit, displayOnly: boolean): string[] {
	return displayOnly ? hit.display_categories : [...hit.categories, ...hit.display_categories]
}

function searchHitEnvironment(hit: HostingSearchHit): SearchEnvironment | undefined {
	const value = hit.environment[0]
	return SEARCH_ENVIRONMENTS.includes(value as SearchEnvironment)
		? (value as SearchEnvironment)
		: undefined
}

function searchProjectLink(hit: HostingSearchHit): string {
	return `/project/${hit.slug || hit.project_id}`
}

function scheduleContentSearch(delay = 350) {
	if (tab.value !== 3 || !contentKind.value) return
	clearTimeout(searchTimer)
	searchTimer = setTimeout(() => void searchProjects(), delay)
}

function onSearchSortChange() {
	searchPage.value = 1
	scheduleContentSearch(0)
}

function onSearchPageChange(page: number) {
	searchPage.value = page
	void searchProjects()
}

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
		const result = await hostingSearchProjects(serverId.value, searchQuery.value, {
			sort: searchSort.value,
			offset: (searchPage.value - 1) * SEARCH_PAGE_SIZE,
		})
		if (request !== searchRequest) return
		searchResults.value = result.hits
		searchTotal.value = result.total_hits
	} catch (e) {
		if (request !== searchRequest) return
		searchError.value = cleanError(e)
		searchResults.value = []
		searchTotal.value = 0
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
		installedProjectIds.value = new Set(installedProjectIds.value).add(hit.project_id)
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
	searchPage.value = 1
	scheduleContentSearch()
})

watch(searchSort, onSearchSortChange)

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
	<TabbedModal
		v-if="server"
		ref="settingsModal"
		:tabs="settingsTabs"
		:header="formatMessage(messages.settingsTitle)"
		width="820px"
		max-width="820px"
		height="min(760px, calc(100dvh - 6rem))"
	>
		<template #breadcrumb>
			<span class="truncate">{{ server.name }}</span>
		</template>
		<template #content="{ index }">
			<div class="flex flex-col gap-6">
				<Admonition v-if="settingsError" type="critical" class="shadow-none">
					{{ settingsError }}
				</Admonition>

				<template v-if="index === 0">
					<section class="flex flex-col gap-3">
						<div>
							<h2 class="m-0 text-lg font-semibold text-contrast">
								{{ formatMessage(messages.settingsIconTitle) }}
							</h2>
							<p class="m-0 mt-1 text-sm text-secondary">
								{{ formatMessage(messages.settingsIconDescription) }}
							</p>
						</div>
						<div class="flex flex-wrap items-center gap-4">
							<img
								v-if="server.icon"
								:src="server.icon"
								alt=""
								class="size-20 shrink-0 rounded-2xl border border-surface-4 object-cover"
							/>
							<div
								v-else
								class="flex size-20 shrink-0 items-center justify-center rounded-2xl border border-surface-4 bg-surface-2 text-secondary"
							>
								<ServerStackIcon class="size-9" />
							</div>
							<div class="flex flex-wrap gap-2">
								<Button
									type="outlined"
									:disabled="savingIcon"
									:loading="savingIcon"
									@click="pickServerIcon"
								>
									<UploadIcon v-if="!savingIcon" />
									{{
										formatMessage(
											server.icon ? messages.settingsIconChange : messages.settingsIconChoose,
										)
									}}
								</Button>
								<Button
									v-if="server.icon"
									type="outlined"
									:disabled="savingIcon"
									@click="removeServerIcon"
								>
									<TrashIcon />
									{{ formatMessage(messages.settingsIconRemove) }}
								</Button>
							</div>
						</div>
					</section>

					<div class="h-px bg-surface-5" />

					<section class="flex flex-col gap-3">
						<div>
							<h2 class="m-0 text-lg font-semibold text-contrast">
								{{ formatMessage(messages.settingsMemoryTitle) }}
							</h2>
							<p class="m-0 mt-1 text-sm text-secondary">
								{{ formatMessage(messages.settingsMemoryDescription) }}
							</p>
						</div>
						<MemorySlider
							v-model="memoryMb"
							:aria-label="formatMessage(messages.settingsMemoryTitle)"
						/>
						<p class="m-0 text-sm text-secondary">
							{{ memoryMb }} Mo · {{ (memoryMb / 1024).toFixed(1) }} Go
						</p>
						<div class="flex items-center gap-3">
							<Button
								type="colored"
								color="brand"
								:loading="savingMemory"
								:disabled="savingMemory || memoryMb === server.memory_mb"
								@click="saveMemory"
							>
								<SaveIcon v-if="!savingMemory" />
								{{ formatMessage(messages.settingsSave) }}
							</Button>
							<span v-if="memorySaved" class="flex items-center gap-1 text-sm text-green">
								<CheckIcon class="size-4" />
								{{ formatMessage(messages.settingsSaved) }}
							</span>
						</div>
						<Admonition type="info" class="shadow-none">
							{{ formatMessage(messages.settingsMemoryRestart) }}
						</Admonition>
					</section>

					<div class="h-px bg-surface-5" />

					<section class="flex flex-col gap-3">
						<div>
							<h2 class="m-0 text-lg font-semibold text-contrast">
								{{ formatMessage(messages.settingsSubdomainTitle) }}
							</h2>
							<p class="m-0 mt-1 text-sm text-secondary">
								{{
									domainSuffix
										? formatMessage(messages.settingsSubdomainDescription, {
												domain: domainSuffix,
											})
										: formatMessage(messages.settingsSubdomainNoDomain)
								}}
							</p>
						</div>
						<template v-if="domainSuffix">
							<div class="flex flex-wrap items-center gap-2">
								<Input
									v-model="subdomain"
									class="min-w-0 flex-1"
									:placeholder="server.subdomain ?? ''"
									maxlength="63"
									autocomplete="off"
								/>
								<span class="font-mono text-sm text-secondary">.{{ domainSuffix }}</span>
							</div>
							<p v-if="subdomain.trim()" class="m-0 font-mono text-sm text-contrast">
								{{ subdomain.trim().toLowerCase() }}.{{ domainSuffix }}
							</p>
							<div class="flex items-center gap-3">
								<Button
									type="colored"
									color="brand"
									:loading="savingSubdomain"
									:disabled="savingSubdomain || subdomain === (server.subdomain ?? '')"
									@click="saveSubdomain"
								>
									<SaveIcon v-if="!savingSubdomain" />
									{{ formatMessage(messages.settingsSave) }}
								</Button>
								<span v-if="subdomainSaved" class="flex items-center gap-1 text-sm text-green">
									<CheckIcon class="size-4" />
									{{ formatMessage(messages.settingsSaved) }}
								</span>
							</div>
						</template>
					</section>
				</template>

				<template v-else>
					<div>
						<h2 class="m-0 text-lg font-semibold text-contrast">
							{{ formatMessage(messages.propertiesTitle) }}
						</h2>
						<p class="m-0 mt-1 text-sm text-secondary">
							{{ formatMessage(messages.propertiesDescription) }}
						</p>
					</div>

					<div v-if="propertiesLoading" class="flex items-center gap-2 py-6 text-secondary">
						<SpinnerIcon class="size-4 animate-spin" />
						{{ formatMessage(messages.propertiesLoading) }}
					</div>

					<template v-else>
						<section class="flex flex-col gap-3">
							<h3 class="m-0 text-base font-semibold text-contrast">
								{{ formatMessage(messages.propertiesGeneral) }}
							</h3>
							<div class="grid gap-4 sm:grid-cols-2">
								<label class="flex flex-col gap-1.5 sm:col-span-2">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesMotd) }}
									</span>
									<Input v-model="propertiesForm.motd" maxlength="120" autocomplete="off" />
								</label>
								<label class="flex flex-col gap-1.5">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesMaxPlayers) }}
									</span>
									<Input
										v-model="propertiesForm.maxPlayers"
										type="number"
										:min="1"
										:max="1000"
										step="1"
									/>
								</label>
								<label class="flex flex-col gap-1.5">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesLevelName) }}
									</span>
									<Input v-model="propertiesForm.levelName" maxlength="64" autocomplete="off" />
								</label>
								<div class="flex flex-col gap-1.5 sm:col-span-2">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesDifficulty) }}
									</span>
									<SegmentedControl
										v-model="propertiesForm.difficulty"
										:items="difficultyItems"
										:format-label="formatDifficulty"
										:aria-label="formatMessage(messages.propertiesDifficulty)"
										full-width
									/>
								</div>
								<div class="flex flex-col gap-1.5 sm:col-span-2">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesGamemode) }}
									</span>
									<SegmentedControl
										v-model="propertiesForm.gamemode"
										:items="gamemodeItems"
										:format-label="formatGamemode"
										:aria-label="formatMessage(messages.propertiesGamemode)"
										full-width
									/>
								</div>
							</div>
						</section>

						<section class="flex flex-col gap-3">
							<h3 class="m-0 text-base font-semibold text-contrast">
								{{ formatMessage(messages.propertiesGameplay) }}
							</h3>
							<div class="grid gap-2 sm:grid-cols-2">
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesOnlineMode) }}
									</span>
									<Toggle
										v-model="propertiesForm.onlineMode"
										:aria-label="formatMessage(messages.propertiesOnlineMode)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesPvp) }}
									</span>
									<Toggle
										v-model="propertiesForm.pvp"
										:aria-label="formatMessage(messages.propertiesPvp)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesWhiteList) }}
									</span>
									<Toggle
										v-model="propertiesForm.whiteList"
										:aria-label="formatMessage(messages.propertiesWhiteList)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesEnforceWhitelist) }}
									</span>
									<Toggle
										v-model="propertiesForm.enforceWhitelist"
										:aria-label="formatMessage(messages.propertiesEnforceWhitelist)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesHardcore) }}
									</span>
									<Toggle
										v-model="propertiesForm.hardcore"
										:aria-label="formatMessage(messages.propertiesHardcore)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesAllowFlight) }}
									</span>
									<Toggle
										v-model="propertiesForm.allowFlight"
										:aria-label="formatMessage(messages.propertiesAllowFlight)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesEnableCommandBlock) }}
									</span>
									<Toggle
										v-model="propertiesForm.enableCommandBlock"
										:aria-label="formatMessage(messages.propertiesEnableCommandBlock)"
									/>
								</div>
							</div>
						</section>

						<section class="flex flex-col gap-3">
							<h3 class="m-0 text-base font-semibold text-contrast">
								{{ formatMessage(messages.propertiesWorld) }}
							</h3>
							<div class="grid gap-4 sm:grid-cols-3">
								<label class="flex flex-col gap-1.5">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesViewDistance) }}
									</span>
									<Input
										v-model="propertiesForm.viewDistance"
										type="number"
										:min="2"
										:max="32"
										step="1"
									/>
								</label>
								<label class="flex flex-col gap-1.5">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesSimulationDistance) }}
									</span>
									<Input
										v-model="propertiesForm.simulationDistance"
										type="number"
										:min="2"
										:max="32"
										step="1"
									/>
								</label>
								<label class="flex flex-col gap-1.5">
									<span class="text-sm font-semibold text-contrast">
										{{ formatMessage(messages.propertiesSpawnProtection) }}
									</span>
									<Input
										v-model="propertiesForm.spawnProtection"
										type="number"
										:min="0"
										:max="1000"
										step="1"
									/>
								</label>
							</div>
							<div class="grid gap-2 sm:grid-cols-2">
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesAllowNether) }}
									</span>
									<Toggle
										v-model="propertiesForm.allowNether"
										:aria-label="formatMessage(messages.propertiesAllowNether)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesSpawnMonsters) }}
									</span>
									<Toggle
										v-model="propertiesForm.spawnMonsters"
										:aria-label="formatMessage(messages.propertiesSpawnMonsters)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesSpawnAnimals) }}
									</span>
									<Toggle
										v-model="propertiesForm.spawnAnimals"
										:aria-label="formatMessage(messages.propertiesSpawnAnimals)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesSpawnNpcs) }}
									</span>
									<Toggle
										v-model="propertiesForm.spawnNpcs"
										:aria-label="formatMessage(messages.propertiesSpawnNpcs)"
									/>
								</div>
								<div
									class="flex items-center justify-between gap-3 rounded-xl border border-surface-4 bg-surface-2 px-3 py-2.5"
								>
									<span class="text-sm font-medium text-contrast">
										{{ formatMessage(messages.propertiesGenerateStructures) }}
									</span>
									<Toggle
										v-model="propertiesForm.generateStructures"
										:aria-label="formatMessage(messages.propertiesGenerateStructures)"
									/>
								</div>
							</div>
						</section>

						<div class="flex items-center gap-3">
							<Button
								type="colored"
								color="brand"
								:loading="propertiesSaving"
								:disabled="propertiesSaving"
								@click="saveProperties"
							>
								<SaveIcon v-if="!propertiesSaving" />
								{{ formatMessage(messages.settingsSave) }}
							</Button>
							<span v-if="propertiesSaved" class="flex items-center gap-1 text-sm text-green">
								<CheckIcon class="size-4" />
								{{ formatMessage(messages.settingsSaved) }}
							</span>
						</div>
					</template>
				</template>
			</div>
		</template>
	</TabbedModal>
	<DeleteServerModal ref="deleteModal" @confirm="confirmDeleteServer" />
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
					<IconButton type="base" :label="formatMessage(messages.settings)" @click="openSettings">
						<SettingsIcon />
					</IconButton>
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
					<div v-if="server.custom_address || server.address" class="mt-2 flex flex-col gap-2">
						<div class="flex items-center justify-between gap-2">
							<code class="min-w-0 select-all break-all font-mono text-base text-contrast">
								{{ displayAddress }}
							</code>
							<Button type="outlined" size="sm" @click="copyAddress">
								<CheckIcon v-if="copying" class="text-green" />
								<CopyIcon v-else />
								{{ formatMessage(copying ? messages.copied : messages.copy) }}
							</Button>
						</div>
						<code
							v-if="server.address && (server.custom_address || server.subdomain)"
							class="block select-all break-all font-mono text-xs text-secondary"
						>
							tunnel : {{ server.address }}
						</code>
						<div
							v-if="server.domain_error"
							class="flex flex-wrap items-center justify-between gap-2"
						>
							<p class="m-0 min-w-0 flex-1 break-words text-sm text-red">
								{{ server.domain_error }}
							</p>
							<Button type="outlined" size="sm" :loading="retryingDomain" @click="retryDomain">
								{{ formatMessage(messages.domainRetry) }}
							</Button>
						</div>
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
				<div
					v-if="editingFile"
					class="flex min-h-[32rem] flex-1 flex-col gap-3 rounded-2xl border border-surface-4 bg-bg-raised p-4 shadow-card"
				>
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div class="flex min-w-0 items-center gap-2">
							<Button type="outlined" size="sm" @click="closeEditor">
								<ArrowLeftIcon />
								{{ formatMessage(messages.filesBack) }}
							</Button>
							<code class="truncate font-mono text-sm text-contrast">{{ editingFile }}</code>
						</div>
						<Button type="colored" color="brand" size="sm" :loading="savingFile" @click="saveFile">
							<CheckIcon v-if="savedFile" />
							<SaveIcon v-else />
							{{ formatMessage(savedFile ? messages.filesSaved : messages.filesSave) }}
						</Button>
					</div>
					<textarea
						v-model="editorContent"
						spellcheck="false"
						class="min-h-[28rem] w-full flex-1 resize-y rounded-xl border border-surface-4 bg-surface-2 -2 p-3 font-mono text-sm text-contrast outline-none transition-colors focus:border-brand"
					/>
				</div>

				<template v-else>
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
							<Button
								type="outlined"
								size="sm"
								:disabled="filesBusy"
								@click="openCreateItem('file')"
							>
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
					<p class="m-0 text-sm text-secondary">
						{{ formatMessage(messages.filesEditHint) }}
					</p>
				</template>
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
						<Avatar :src="playerHeadUrl(name)" size="28px" pixelated alt="" />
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

					<div class="flex flex-col gap-4">
						<div class="flex flex-col gap-1">
							<div class="flex items-center gap-2">
								<SearchIcon class="size-4 text-brand" />
								<h3 class="m-0 text-base font-bold text-contrast">
									{{ formatMessage(messages.contentModrinth) }}
								</h3>
								<SpinnerIcon v-if="searchLoading" class="size-4 animate-spin text-secondary" />
							</div>
							<p class="m-0 text-xs text-secondary">
								{{ formatMessage(messages.contentSearchHint) }}
							</p>
							<div class="mt-2 flex flex-wrap gap-2">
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
						</div>

						<ListToolbar
							v-model:search="searchQuery"
							:search-placeholder="searchPlaceholder"
							:search-label="searchPlaceholder"
							:search-maxlength="64"
							:page="searchPage"
							:page-count="searchPageCount"
							@switch-page="onSearchPageChange"
						>
							<template #controls>
								<SelectMenu
									v-model="searchSort"
									:options="searchSortOptions"
									:icon="ArrowUpDownIcon"
									:label="formatMessage(messages.contentSortLabel)"
								/>
							</template>
						</ListToolbar>

						<Admonition v-if="searchError" type="critical" class="shadow-none">
							{{ searchError }}
						</Admonition>
						<div
							v-if="searchLoading && !searchResults.length"
							class="flex items-center justify-center gap-2 p-4 text-sm text-secondary"
						>
							<SpinnerIcon class="size-4 animate-spin" />
						</div>
						<div
							v-else-if="!searchError && !searchResults.length"
							class="rounded-xl bg-surface-2 p-4 text-center text-sm text-secondary"
						>
							{{ formatMessage(messages.contentSearchEmpty) }}
						</div>
						<div v-else-if="searchResults.length" class="flex flex-col gap-3">
							<ProjectCard
								v-for="hit in searchResults"
								:key="hit.project_id"
								layout="list"
								:link="searchProjectLink(hit)"
								:title="hit.title"
								:icon-url="hit.icon_url ?? undefined"
								:author="hit.author ? { name: hit.author } : undefined"
								:summary="hit.description"
								:tags="searchHitTags(hit, true)"
								:all-tags="searchHitTags(hit, false)"
								:downloads="hit.downloads"
								:followers="hit.followers"
								:date-updated="hit.date_modified ?? undefined"
								:date-published="hit.date_created ?? undefined"
								:color="hit.color ?? undefined"
								:environment="searchHitEnvironment(hit)"
								:max-tags="4"
							>
								<template #actions>
									<Button
										v-if="installedProjectIds.has(hit.project_id)"
										type="outlined"
										color="green"
										size="sm"
										class="pointer-events-none"
									>
										<CheckIcon />
										{{ formatMessage(messages.contentInstalledState) }}
									</Button>
									<Button
										v-else
										type="outlined"
										color="green"
										size="sm"
										:loading="installingProjectId === hit.project_id"
										:disabled="
											installingProjectId !== null && installingProjectId !== hit.project_id
										"
										@click.stop="installContent(hit)"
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
								</template>
							</ProjectCard>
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
