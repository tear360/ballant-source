<script setup lang="ts">
import {
	CheckIcon,
	ChevronDownIcon,
	CopyIcon,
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
	defineMessages,
	IconButton,
	Input,
	NewModal,
	TeleportOverflowMenu,
	useVIntl,
	type ButtonMenuOption,
} from '@modrinth/ui'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import {
	cleanError,
	hostingCreate,
	hostingDelete,
	hostingList,
	hostingStart,
	hostingStop,
	hostingVersions,
	type HostingServer,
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
	removeConfirm: {
		id: 'hosting.local.remove-confirm',
		defaultMessage: 'Clique encore pour supprimer',
	},
	online: { id: 'hosting.local.online', defaultMessage: 'En ligne' },
	offline: { id: 'hosting.local.offline', defaultMessage: 'Arrêté' },
	connecting: {
		id: 'hosting.local.connecting',
		defaultMessage: 'Préparation du tunnel...',
	},
	copied: { id: 'hosting.local.copied', defaultMessage: 'Adresse copiée' },
	copy: { id: 'hosting.local.copy', defaultMessage: 'Copier l’adresse' },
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
const createError = ref('')
const modal = ref<InstanceType<typeof NewModal>>()
const creating = ref(false)
const name = ref('')
const software = ref('vanilla')
const mcVersion = ref('')
const versions = ref<string[]>([])
const versionsLoading = ref(false)
const busyId = ref<string | null>(null)
const copiedId = ref<string | null>(null)
const confirmDeleteId = ref<string | null>(null)
let confirmTimer: ReturnType<typeof setTimeout> | undefined

const softwareOptions = [
	{ value: 'vanilla', label: 'Vanilla' },
	{ value: 'paper', label: 'Paper' },
	{ value: 'purpur', label: 'Purpur' },
	{ value: 'spigot', label: 'Spigot' },
	{ value: 'fabric', label: 'Fabric' },
	{ value: 'forge', label: 'Forge' },
]

const errorText = computed(() => cleanError(error.value))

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
	try {
		await hostingCreate(name.value, software.value, mcVersion.value)
		modal.value?.hide()
		await refresh()
	} catch (e) {
		createError.value = cleanError(e)
	} finally {
		creating.value = false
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

async function deleteServer(server: HostingServer) {
	if (confirmDeleteId.value !== server.id) {
		confirmDeleteId.value = server.id
		clearTimeout(confirmTimer)
		confirmTimer = setTimeout(() => (confirmDeleteId.value = null), 4000)
		return
	}
	confirmDeleteId.value = null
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

async function copyAddress(server: HostingServer) {
	if (!server.address) return
	try {
		await navigator.clipboard.writeText(server.address)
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
	refreshTimer = setInterval(refresh, 3000)
})

onUnmounted(() => {
	clearInterval(refreshTimer)
	clearTimeout(confirmTimer)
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
				<Button type="colored" color="brand" @click="openCreate">
					<PlusIcon />
					{{ formatMessage(messages.create) }}
				</Button>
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
						<div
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
							<span class="text-xs text-secondary">
								{{ server.address ?? (server.running ? formatMessage(messages.connecting) : '') }}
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
							v-if="server.running && server.address"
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
							:label="
								formatMessage(
									confirmDeleteId === server.id ? messages.removeConfirm : messages.remove,
								)
							"
							:disabled="busyId === server.id"
							@click="deleteServer(server)"
						>
							<TrashIcon />
						</IconButton>
					</div>
				</div>
			</div>
		</div>

		<NewModal ref="modal" :header="formatMessage(messages.create)" max-width="520px">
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
				<Admonition v-if="createError" type="critical" class="shadow-none">
					{{ createError }}
				</Admonition>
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
	</div>
</template>
