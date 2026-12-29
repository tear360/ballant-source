<script setup lang="ts">
import {
	CheckIcon,
	ChevronDownIcon,
	CopyIcon,
	GlobeIcon,
	PlayIcon,
	PlusIcon,
	ServerStackIcon,
	SpinnerIcon,
	StopCircleIcon,
	TrashIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	type ButtonMenuOption,
	defineMessages,
	IconButton,
	Input,
	NewModal,
	TeleportOverflowMenu,
	useVIntl,
} from '@modrinth/ui'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import DeleteServerModal from '@/features/hosting/delete-server-modal.vue'
import {
	cleanError,
	hostingCreate,
	type HostingCreateProgress,
	hostingDelete,
	hostingGetDomain,
	hostingList,
	type HostingServer,
	hostingSetDomain,
	hostingStart,
	hostingStop,
	hostingVersions,
} from '@/helpers/hosting'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'

defineOptions({ name: 'HostingPage' })

const router = useRouter()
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
	emptyHint: {
		id: 'hosting.local.empty-hint',
		defaultMessage: 'Choisis un logiciel et une version. Le launcher installe tout.',
	},
	start: { id: 'hosting.local.start', defaultMessage: 'Démarrer' },
	starting: { id: 'hosting.local.starting', defaultMessage: 'Démarrage...' },
	stop: { id: 'hosting.local.stop', defaultMessage: 'Arrêter' },
	remove: { id: 'hosting.local.remove', defaultMessage: 'Supprimer' },
	online: { id: 'hosting.local.online', defaultMessage: 'En ligne' },
	offline: { id: 'hosting.local.offline', defaultMessage: 'Arrêté' },
	connecting: {
		id: 'hosting.local.connecting',
		defaultMessage: 'Préparation du tunnel...',
	},
	tunnelUnavailable: {
		id: 'hosting.local.tunnel-unavailable',
		defaultMessage: 'Tunnel indisponible',
	},
	copied: { id: 'hosting.local.copied', defaultMessage: 'Adresse copiée' },
	copy: { id: 'hosting.local.copy', defaultMessage: 'Copier l’adresse' },
	versionsLoading: {
		id: 'hosting.local.versions-loading',
		defaultMessage: 'Chargement des versions...',
	},
	progressPreparing: {
		id: 'hosting.local.progress.preparing',
		defaultMessage: 'Préparation du serveur...',
	},
	progressDownload: {
		id: 'hosting.local.progress.download',
		defaultMessage: 'Téléchargement des fichiers du serveur...',
	},
	progressJava: {
		id: 'hosting.local.progress.java',
		defaultMessage: 'Installation de Java {version} dans le launcher...',
	},
	progressInstall: {
		id: 'hosting.local.progress.install',
		defaultMessage: 'Installation de {software}...',
	},
	progressBuild: {
		id: 'hosting.local.progress.build',
		defaultMessage: 'Compilation de Spigot. Cette opération peut prendre plusieurs minutes.',
	},
	progressFinalize: {
		id: 'hosting.local.progress.finalize',
		defaultMessage: 'Finalisation du serveur...',
	},
	createInfo: {
		id: 'hosting.local.create-info',
		defaultMessage:
			'La création télécharge les fichiers du serveur Minecraft. Forge, Fabric et Spigot nécessitent aussi Java; le launcher l’installe si la version requise manque.',
	},
	domainButton: { id: 'hosting.domain.button', defaultMessage: 'Domaine' },
	domainTitle: { id: 'hosting.domain.title', defaultMessage: 'Domaine personnalisé' },
	domainDescription: {
		id: 'hosting.domain.description',
		defaultMessage:
			'Chaque serveur obtient une adresse comme vanille.chorizo.dpdns.org. Le launcher crée et met à jour l’enregistrement DNS tout seul.',
	},
	domainLabel: { id: 'hosting.domain.label', defaultMessage: 'Domaine' },
	domainPlaceholder: {
		id: 'hosting.domain.placeholder',
		defaultMessage: 'chorizo.dpdns.org',
	},
	domainTokenLabel: {
		id: 'hosting.domain.token-label',
		defaultMessage: 'Jeton API Cloudflare',
	},
	domainTokenPlaceholder: {
		id: 'hosting.domain.token-placeholder',
		defaultMessage: 'Aucun jeton nécessaire (géré automatiquement)',
	},
	domainTokenSaved: {
		id: 'hosting.domain.token-saved',
		defaultMessage: 'Jeton enregistré sur ce PC. Laisse vide pour le garder.',
	},
	domainTokenHelp: {
		id: 'hosting.domain.token-help',
		defaultMessage:
			'Le domaine chorizo.dpdns.org est géré par un relais partagé : aucun jeton n’est nécessaire. Remplis le jeton seulement pour utiliser un autre domaine. Le jeton reste sur ce PC et n’est jamais envoyé aux joueurs.',
	},
	domainInfo: {
		id: 'hosting.domain.info',
		defaultMessage:
			'Les joueurs Java se connectent avec l’adresse personnalisée. Bedrock garde l’adresse du tunnel.',
	},
	domainSave: { id: 'hosting.domain.save', defaultMessage: 'Enregistrer' },
	domainSaved: { id: 'hosting.domain.saved', defaultMessage: 'Domaine enregistré' },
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
const createError = ref('')
const modal = ref<InstanceType<typeof NewModal>>()
const creating = ref(false)
const creationProgress = ref<HostingCreateProgress | null>(null)
const name = ref('')
const software = ref('vanilla')
const mcVersion = ref('')
const versions = ref<string[]>([])
const versionsLoading = ref(false)
const busyId = ref<string | null>(null)
const copiedId = ref<string | null>(null)
const deleteModal = ref<InstanceType<typeof DeleteServerModal> | null>(null)
const serverToDelete = ref<HostingServer | null>(null)
const domainModal = ref<InstanceType<typeof NewModal>>()
const domain = ref<string | null>(null)
const tokenSet = ref(false)
const domainInput = ref('')
const tokenInput = ref('')
const savingDomain = ref(false)
const domainError = ref('')
const domainSaved = ref(false)

const softwareOptions = [
	{ value: 'vanilla', label: 'Vanilla' },
	{ value: 'paper', label: 'Paper' },
	{ value: 'purpur', label: 'Purpur' },
	{ value: 'spigot', label: 'Spigot' },
	{ value: 'fabric', label: 'Fabric' },
	{ value: 'forge', label: 'Forge' },
]

const errorText = computed(() => cleanError(error.value))
const stagePercent: Record<HostingCreateProgress['stage'], number> = {
	preparing: 5,
	download: 20,
	java: 35,
	install: 60,
	build: 60,
	finalize: 90,
}
const creationPercent = computed(() => {
	const progress = creationProgress.value
	if (!progress) return 0
	const percent = progress.percent ?? stagePercent[progress.stage]
	return Math.max(0, Math.min(100, Math.round(percent)))
})
const creationStatus = computed(() => {
	const stage = creationProgress.value?.stage
	if (stage === 'download') return formatMessage(messages.progressDownload)
	if (stage === 'java') {
		return formatMessage(messages.progressJava, {
			version: creationProgress.value?.javaVersion ?? '',
		})
	}
	if (stage === 'install') {
		return formatMessage(messages.progressInstall, { software: selectedSoftwareLabel.value })
	}
	if (stage === 'build') return formatMessage(messages.progressBuild)
	if (stage === 'finalize') return formatMessage(messages.progressFinalize)
	return formatMessage(messages.progressPreparing)
})

const selectedSoftwareLabel = computed(
	() => softwareOptions.find((option) => option.value === software.value)?.label ?? '',
)

const softwareMenuOptions = computed<ButtonMenuOption[]>(() =>
	softwareOptions.map((option) => ({
		id: option.value,
		label: option.label,
		selected: software.value === option.value,
		action: () => (software.value = option.value),
	})),
)

const versionMenuOptions = computed<ButtonMenuOption[]>(() =>
	versions.value.map((version) => ({
		id: `version-${version}`,
		label: version,
		selected: mcVersion.value === version,
		action: () => (mcVersion.value = version),
	})),
)

async function refresh() {
	try {
		servers.value = await hostingList()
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
		const list = await hostingVersions(software.value)
		versions.value = list
		if (list.length && !list.includes(mcVersion.value)) mcVersion.value = list[0]
	} catch (e) {
		createError.value = cleanError(e)
	} finally {
		versionsLoading.value = false
	}
}

watch(software, () => {
	if (modal.value) void loadVersions()
})

async function openCreate() {
	error.value = ''
	createError.value = ''
	name.value = ''
	modal.value?.show()
	if (!versions.value.length) await loadVersions()
}

async function createServer() {
	createError.value = ''
	if (!name.value.trim() || !mcVersion.value) return
	creating.value = true
	creationProgress.value = { stage: 'preparing' }
	let created = false
	try {
		await hostingCreate(name.value, software.value, mcVersion.value, (progress) => {
			creationProgress.value = progress
		})
		created = true
		await refresh()
	} catch (e) {
		createError.value = cleanError(e)
	} finally {
		creating.value = false
		creationProgress.value = null
		if (created) {
			await nextTick()
			modal.value?.hide()
		}
	}
}

async function startServer(server: HostingServer) {
	error.value = ''
	busyId.value = server.id
	try {
		await hostingStart(server.id)
		await refresh()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		busyId.value = null
	}
}

async function stopServer(server: HostingServer) {
	error.value = ''
	busyId.value = server.id
	try {
		await hostingStop(server.id)
		await refresh()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		busyId.value = null
	}
}

function deleteServer(server: HostingServer) {
	serverToDelete.value = server
	deleteModal.value?.show(server.name)
}

async function confirmDeleteServer() {
	const server = serverToDelete.value
	if (!server) return
	serverToDelete.value = null
	error.value = ''
	busyId.value = server.id
	try {
		await hostingDelete(server.id)
		await refresh()
	} catch (e) {
		error.value = cleanError(e)
	} finally {
		busyId.value = null
	}
}

function addressFor(server: HostingServer): string | null {
	return server.custom_address ?? server.address
}

async function loadDomain() {
	try {
		const current = await hostingGetDomain()
		domain.value = current.domain
		tokenSet.value = current.token_set
	} catch (e) {
		console.error('hosting_get_domain failed', e)
	}
}

function openDomain() {
	domainError.value = ''
	domainSaved.value = false
	domainInput.value = domain.value ?? ''
	tokenInput.value = ''
	domainModal.value?.show()
}

async function saveDomain() {
	if (savingDomain.value) return
	domainError.value = ''
	savingDomain.value = true
	try {
		const updated = await hostingSetDomain(domainInput.value, tokenInput.value.trim() || null)
		domain.value = updated.domain
		tokenSet.value = updated.token_set
		tokenInput.value = ''
		domainSaved.value = true
		await refresh()
	} catch (e) {
		domainError.value = cleanError(e)
	} finally {
		savingDomain.value = false
	}
}

async function copyAddress(server: HostingServer) {
	const address = addressFor(server)
	if (!address) return
	try {
		await navigator.clipboard.writeText(address)
		copiedId.value = server.id
		setTimeout(() => {
			if (copiedId.value === server.id) copiedId.value = null
		}, 2000)
	} catch (e) {
		console.error('clipboard failed', e)
	}
}

function openServer(server: HostingServer) {
	void router.push(`/hosting/${server.id}`)
}

let refreshTimer: ReturnType<typeof setInterval> | undefined

onMounted(() => {
	void refresh()
	void loadDomain()
	refreshTimer = setInterval(refresh, 3000)
})

onUnmounted(() => {
	clearInterval(refreshTimer)
})
</script>

<template>
	<div class="box-border h-full overflow-y-auto p-6">
		<div class="mx-auto flex max-w-5xl flex-col gap-6">
			<div class="flex flex-wrap items-start justify-between gap-4">
				<div class="flex items-center gap-3">
					<div class="flex size-12 items-center justify-center rounded-2xl bg-button-bg">
						<ServerStackIcon class="size-7 text-brand" />
					</div>
					<div>
						<h1 class="m-0 text-2xl font-extrabold text-contrast">
							{{ formatMessage(messages.title) }}
						</h1>
						<p class="m-0 text-secondary">{{ formatMessage(messages.subtitle) }}</p>
					</div>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<Button type="outlined" @click="openDomain">
						<GlobeIcon />
						{{ formatMessage(messages.domainButton) }}
					</Button>
					<Button type="colored" color="brand" @click="openCreate">
						<PlusIcon />
						{{ formatMessage(messages.create) }}
					</Button>
				</div>
			</div>

			<Admonition v-if="errorText" type="critical" class="shadow-none">
				{{ errorText }}
			</Admonition>

			<div
				v-if="!loading && !servers.length"
				class="flex flex-col items-center gap-4 rounded-2xl border border-surface-4 bg-bg-raised p-10 text-center shadow-card"
			>
				<div class="flex size-16 items-center justify-center rounded-2xl bg-button-bg">
					<ServerStackIcon class="size-9 text-brand" />
				</div>
				<div class="flex flex-col gap-1">
					<h2 class="m-0 text-lg font-bold text-contrast">{{ formatMessage(messages.empty) }}</h2>
					<p class="m-0 text-secondary">{{ formatMessage(messages.emptyHint) }}</p>
				</div>
				<Button type="colored" color="brand" size="lg" @click="openCreate">
					<PlusIcon />
					{{ formatMessage(messages.create) }}
				</Button>
			</div>

			<div v-else class="grid gap-4 sm:grid-cols-2">
				<div
					v-for="server in servers"
					:key="server.id"
					class="group flex cursor-pointer flex-col gap-4 rounded-2xl border border-surface-4 bg-bg-raised p-5 shadow-card transition-all duration-150 hover:-translate-y-0.5 hover:border-brand hover:shadow-card"
					@click="openServer(server)"
				>
					<div class="flex items-start gap-3">
						<img
							v-if="server.icon"
							:src="server.icon"
							alt=""
							class="size-11 shrink-0 rounded-xl bg-button-bg object-cover"
						/>
						<div
							v-else
							class="flex size-11 shrink-0 items-center justify-center rounded-xl bg-button-bg transition-colors"
						>
							<ServerStackIcon class="size-6 text-brand" />
						</div>
						<div class="min-w-0 flex-1">
							<h2 class="m-0 truncate text-lg font-bold text-contrast">{{ server.name }}</h2>
							<p class="m-0 text-sm capitalize text-secondary">
								{{ server.software }} · {{ server.mc_version }}
							</p>
						</div>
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

					<div class="rounded-xl border border-surface-4 bg-surface-2 p-3">
						<div class="flex items-center justify-between gap-2">
							<code class="min-w-0 truncate font-mono text-sm text-contrast">
								localhost:{{ server.port }}
							</code>
							<span
								class="text-xs"
								:class="server.tunnel_error || server.domain_error ? 'text-red' : 'text-secondary'"
								:title="server.tunnel_error ?? server.domain_error ?? undefined"
							>
								{{
									addressFor(server) ??
									(server.running
										? server.tunnel_error
											? formatMessage(messages.tunnelUnavailable)
											: formatMessage(messages.connecting)
										: '')
								}}
							</span>
						</div>
					</div>

					<div class="mt-auto flex items-center gap-2" @click.stop>
						<Button
							v-if="!server.running"
							type="colored"
							color="brand"
							size="sm"
							:disabled="busyId === server.id"
							:loading="busyId === server.id"
							@click="startServer(server)"
						>
							<PlayIcon v-if="busyId !== server.id" />
							{{ formatMessage(busyId === server.id ? messages.starting : messages.start) }}
						</Button>
						<Button
							v-else
							type="base"
							size="sm"
							:disabled="busyId === server.id"
							@click="stopServer(server)"
						>
							<SpinnerIcon v-if="busyId === server.id" class="animate-spin" />
							<StopCircleIcon v-else />
							{{ formatMessage(messages.stop) }}
						</Button>
						<Button
							v-if="server.running && addressFor(server)"
							type="outlined"
							size="sm"
							@click="copyAddress(server)"
						>
							<CheckIcon v-if="copiedId === server.id" class="text-green" />
							<CopyIcon v-else />
							{{ formatMessage(copiedId === server.id ? messages.copied : messages.copy) }}
						</Button>
						<IconButton
							class="ml-auto"
							type="quiet"
							color="red"
							:label="formatMessage(messages.remove)"
							:disabled="busyId === server.id"
							@click="deleteServer(server)"
						>
							<TrashIcon />
						</IconButton>
					</div>
				</div>
			</div>
		</div>

		<NewModal
			ref="modal"
			:header="formatMessage(messages.create)"
			max-width="520px"
			:disable-close="creating"
		>
			<div class="flex flex-col gap-4">
				<label class="flex flex-col gap-1.5">
					<span class="font-semibold text-contrast">{{ formatMessage(messages.name) }}</span>
					<Input
						v-model="name"
						:placeholder="formatMessage(messages.namePlaceholder)"
						maxlength="40"
						autocomplete="off"
						@keydown.enter.prevent="createServer"
					/>
				</label>
				<div class="grid gap-4 sm:grid-cols-2">
					<div class="flex flex-col gap-1.5">
						<span class="font-semibold text-contrast">{{ formatMessage(messages.software) }}</span>
						<TeleportOverflowMenu
							:label="formatMessage(messages.software)"
							:options="softwareMenuOptions"
							:icon-only="false"
							type="quiet"
							placement="bottom"
							match-trigger-width
							class="!h-auto w-full !justify-between gap-2 rounded-xl !border border-surface-5 !bg-button-bg !px-3 !py-2 text-left font-normal shadow-none"
						>
							<span class="truncate text-contrast">{{ selectedSoftwareLabel }}</span>
							<ChevronDownIcon class="size-4 shrink-0 text-secondary" aria-hidden="true" />
						</TeleportOverflowMenu>
					</div>
					<div class="flex flex-col gap-1.5">
						<span class="font-semibold text-contrast">{{ formatMessage(messages.version) }}</span>
						<TeleportOverflowMenu
							:label="formatMessage(messages.version)"
							:options="versionMenuOptions"
							:icon-only="false"
							type="quiet"
							placement="bottom"
							match-trigger-width
							:disabled="versionsLoading || !versions.length"
							class="!h-auto w-full !justify-between gap-2 rounded-xl !border border-surface-5 !bg-button-bg !px-3 !py-2 text-left font-normal shadow-none"
						>
							<span class="truncate text-contrast" :class="{ 'text-secondary': !mcVersion }">
								{{ versionsLoading ? formatMessage(messages.versionsLoading) : mcVersion }}
							</span>
							<ChevronDownIcon class="size-4 shrink-0 text-secondary" aria-hidden="true" />
						</TeleportOverflowMenu>
					</div>
				</div>
				<Admonition v-if="!creating" type="info" class="shadow-none">
					{{ formatMessage(messages.createInfo) }}
				</Admonition>
				<Admonition v-if="createError" type="critical" class="shadow-none">
					{{ createError }}
				</Admonition>
				<div v-if="creating" class="flex flex-col gap-2 rounded-xl bg-surface-2 p-3">
					<div class="flex items-center justify-between gap-3">
						<p class="m-0 text-sm text-secondary" role="status" aria-live="polite">
							{{ creationStatus }}
						</p>
						<span class="shrink-0 text-xs font-semibold tabular-nums text-secondary">
							{{ creationPercent }} %
						</span>
					</div>
					<div
						class="h-2 overflow-hidden rounded-full bg-surface-4"
						role="progressbar"
						aria-valuemin="0"
						aria-valuemax="100"
						:aria-valuenow="creationPercent"
						:aria-label="creationStatus"
					>
						<div
							class="h-full animate-pulse rounded-full bg-brand transition-all duration-500 ease-out"
							:style="{ width: `${creationPercent}%` }"
						/>
					</div>
				</div>
				<div class="flex justify-end gap-2">
					<Button type="quiet" :disabled="creating" @click="modal?.hide()">
						{{ formatMessage(messages.cancel) }}
					</Button>
					<Button
						type="colored"
						color="brand"
						:disabled="creating || !name.trim() || !mcVersion"
						:loading="creating"
						@click="createServer"
					>
						{{ formatMessage(creating ? messages.creating : messages.submit) }}
					</Button>
				</div>
			</div>
		</NewModal>
		<NewModal ref="domainModal" :header="formatMessage(messages.domainTitle)" max-width="560px">
			<div class="flex flex-col gap-4">
				<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.domainDescription) }}</p>
				<label class="flex flex-col gap-1.5">
					<span class="font-semibold text-contrast">{{ formatMessage(messages.domainLabel) }}</span>
					<Input
						v-model="domainInput"
						:placeholder="formatMessage(messages.domainPlaceholder)"
						autocomplete="off"
					/>
				</label>
				<label class="flex flex-col gap-1.5">
					<span class="font-semibold text-contrast">
						{{ formatMessage(messages.domainTokenLabel) }}
					</span>
					<Input
						v-model="tokenInput"
						type="password"
						:placeholder="
							tokenSet
								? formatMessage(messages.domainTokenSaved)
								: formatMessage(messages.domainTokenPlaceholder)
						"
						autocomplete="off"
					/>
				</label>
				<Admonition type="info" class="shadow-none">
					{{ formatMessage(messages.domainTokenHelp) }}
				</Admonition>
				<Admonition type="info" class="shadow-none">
					{{ formatMessage(messages.domainInfo) }}
				</Admonition>
				<Admonition v-if="domainError" type="critical" class="shadow-none">
					{{ domainError }}
				</Admonition>
				<div class="flex items-center justify-end gap-2">
					<span v-if="domainSaved" class="mr-auto flex items-center gap-1 text-sm text-green">
						<CheckIcon class="size-4" />
						{{ formatMessage(messages.domainSaved) }}
					</span>
					<Button type="quiet" @click="domainModal?.hide()">
						{{ formatMessage(messages.cancel) }}
					</Button>
					<Button
						type="colored"
						color="brand"
						:loading="savingDomain"
						:disabled="savingDomain"
						@click="saveDomain"
					>
						{{ formatMessage(messages.domainSave) }}
					</Button>
				</div>
			</div>
		</NewModal>
		<DeleteServerModal ref="deleteModal" @confirm="confirmDeleteServer" />
	</div>
</template>
