<template>
	<div
		v-if="accounts.length === 0"
		class="card-surface flex flex-col gap-3 bg-button-bg border-surface-5 rounded-xl p-3 shadow-none"
	>
		<span>{{ formatMessage(messages.notSignedIn) }}</span>
		<Button type="colored" color="brand" :disabled="loginDisabled" @click="openLogin()">
			<LogInIcon />
			{{ formatMessage(messages.signInToMinecraft) }}
		</Button>
	</div>
	<TeleportOverflowMenu
		v-else
		:label="formatMessage(commonMessages.switchAccountButton)"
		:options="menuOptions"
		:icon-only="false"
		type="quiet"
		placement="bottom"
		match-trigger-width
		class="card-surface !h-auto w-full !justify-start gap-2 rounded-xl !border border-surface-5 !bg-button-bg !px-3 !py-2 text-left shadow-none"
		@open="open = true"
		@close="open = false"
	>
		<Avatar size="36px" :src="selectedAccount ? avatarUrl : STEVE_HEAD" />
		<span class="flex w-full min-w-0 flex-col items-start">
			<span class="w-full truncate text-left text-contrast">{{
				selectedAccount ? selectedAccount.profile.name : formatMessage(messages.selectAccount)
			}}</span>
			<span class="text-xs font-normal text-secondary">{{
				formatMessage(messages.minecraftAccount)
			}}</span>
		</span>
		<ChevronDownIcon
			class="ml-auto shrink-0 text-secondary transition-transform duration-150"
			:class="{ 'rotate-180': open }"
			aria-hidden="true"
		/>
		<template v-for="account in accounts" :key="account.profile.id" #[accountOptionId(account)]>
			<Avatar :src="getAccountAvatarUrl(account)" size="24px" />
			<span class="truncate">{{ account.profile.name }}</span>
		</template>
	</TeleportOverflowMenu>

	<NewModal ref="loginModal" :header="formatMessage(messages.signInToMinecraft)" max-width="500px">
		<div class="flex flex-col gap-4">
			<p class="m-0 text-secondary">{{ formatMessage(messages.chooseAccountType) }}</p>
			<div class="flex flex-col gap-2">
				<Button
					type="colored"
					color="brand"
					:disabled="loginDisabled"
					class="w-full"
					@click="loginMicrosoft()"
				>
					<SpinnerIcon v-if="loginDisabled" class="animate-spin" />
					<LogInIcon v-else />
					{{ formatMessage(messages.microsoftAccount) }}
				</Button>
				<Button :disabled="loginDisabled" class="w-full" @click="offlineMode = true">
					{{ formatMessage(messages.offlineAccount) }}
				</Button>
			</div>
			<div v-if="offlineMode" class="flex flex-col gap-2">
				<label for="offline-username" class="font-semibold text-contrast">
					{{ formatMessage(messages.offlineUsernameLabel) }}
				</label>
				<Input
					id="offline-username"
					v-model="offlineUsername"
					:placeholder="formatMessage(messages.offlineUsernamePlaceholder)"
					maxlength="16"
					autocomplete="off"
					@keydown.enter.prevent="loginOffline()"
				/>
				<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.offlineUsernameHint) }}</p>
				<p v-if="offlineError" class="m-0 text-sm text-red" role="alert">{{ offlineError }}</p>
				<Button
					type="colored"
					color="brand"
					:disabled="loginDisabled || !offlineUsername.trim()"
					@click="loginOffline()"
				>
					<SpinnerIcon v-if="loginDisabled" class="animate-spin" />
					{{ formatMessage(messages.offlineContinue) }}
				</Button>
			</div>
		</div>
	</NewModal>

	<ConfirmModal
		ref="removeAccountModal"
		:title="formatMessage(messages.removeAccountTitle)"
		:description="
			formatMessage(messages.removeAccountDescription, {
				name: accountToRemove?.profile.name ?? '',
			})
		"
		:proceed-label="formatMessage(messages.removeAccountConfirm)"
		:markdown="false"
		@proceed="confirmRemoveAccount"
	/>
</template>

<script setup lang="ts">
import { ChevronDownIcon, LogInIcon, PlusIcon, SpinnerIcon, XIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	type ButtonMenuOption,
	commonMessages,
	ConfirmModal,
	defineMessages,
	injectNotificationManager,
	Input,
	NewModal,
	TeleportOverflowMenu,
	useVIntl,
} from '@modrinth/ui'
import type { Ref } from 'vue'
import { computed, onUnmounted, ref } from 'vue'

import { useAppEvent } from '@/composables/use-app-event'
import { handleSevereError } from '@/composables/use-error.js'
import {
	get_default_user,
	login as login_flow,
	login_offline,
	remove_user,
	set_default_user,
	users,
} from '@/helpers/auth'
import type { Skin } from '@/helpers/skins'
import { get_available_skins } from '@/helpers/skins'
import { renderOfflineAccountHead, renderSkinHead } from '@/platform/app-lib/skins/commands'

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()

const emit = defineEmits<{
	change: []
}>()

type MinecraftCredential = {
	profile: {
		id: string
		name: string
	}
	refresh_token?: string
}

const STEVE_HEAD = 'https://launcher-files.modrinth.com/assets/steve_head.png'

const accounts: Ref<MinecraftCredential[]> = ref([])
const open = ref(false)

const loginDisabled = ref(false)
const removeAccountModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const accountToRemove = ref<MinecraftCredential | null>(null)
const defaultUser = ref<string | undefined>()
const equippedSkin = ref<Skin | null>(null)
const equippedHeadUrl = ref<string>()
const offlineAccountHeads = ref<Record<string, string>>({})
let headRequest = 0
let skinRequest = 0

async function updateHeadUrl(skin: Skin | null) {
	const request = ++headRequest
	equippedHeadUrl.value = undefined
	if (!skin) return
	const url = await renderSkinHead(skin)
	if (request === headRequest) equippedHeadUrl.value = url
}

onUnmounted(() => {
	headRequest++
	skinRequest++
})

async function refreshAccounts() {
	defaultUser.value = await get_default_user().catch(handleError)
	const userList = await users().catch(handleError)
	accounts.value = Array.isArray(userList) ? [...userList] : []
	accounts.value.sort((a, b) => (a.profile?.name ?? '').localeCompare(b.profile?.name ?? ''))
	const offlineAccounts = accounts.value.filter((account) => account.refresh_token === 'offline')
	const heads = await Promise.all(
		offlineAccounts.map(async (account) => {
			const url = await renderOfflineAccountHead(account.profile.id).catch(() => null)
			return [account.profile.id, url] as const
		}),
	)
	offlineAccountHeads.value = Object.fromEntries(
		heads.filter((entry): entry is readonly [string, string] => !!entry[1]),
	)
}

/** Fetching skins can wait on Mojang for a long time when offline, so the card never blocks on it. */
async function refreshEquippedSkin() {
	const request = ++skinRequest
	try {
		const skins = await get_available_skins()
		if (request !== skinRequest) return
		equippedSkin.value = skins.find((skin) => skin.is_equipped) ?? null

		await updateHeadUrl(equippedSkin.value)
	} catch {
		if (request !== skinRequest) return
		equippedSkin.value = null
		void updateHeadUrl(null)
	}
}

async function refreshValues() {
	await refreshAccounts()
	await refreshEquippedSkin()
}

async function setEquippedSkin(skin: Skin) {
	skinRequest++
	equippedSkin.value = skin

	try {
		await updateHeadUrl(skin)
	} catch (error) {
		console.warn('Failed to get head render for equipped skin:', error)
	}
}

function setLoginDisabled(value: boolean) {
	loginDisabled.value = value
}

defineExpose({
	refreshValues,
	setEquippedSkin,
	setLoginDisabled,
	login: openLogin,
	loginDisabled,
})

await refreshAccounts()
void refreshEquippedSkin()

const selectedAccount = computed(() =>
	accounts.value.find((account) => account.profile.id === defaultUser.value),
)

const avatarUrl = computed(() => {
	const selected = selectedAccount.value
	if (selected?.refresh_token === 'offline') {
		if (equippedHeadUrl.value) return equippedHeadUrl.value
		const stored = offlineAccountHeads.value[selected.profile.id]
		if (stored) return stored
		return STEVE_HEAD
	}
	if (equippedSkin.value?.texture_key) {
		const cachedUrl = equippedHeadUrl.value
		if (cachedUrl) {
			return cachedUrl
		}
		return `https://mc-heads.net/avatar/${equippedSkin.value.texture_key}/128`
	}
	if (selected?.profile?.id) {
		return `https://mc-heads.net/avatar/${selected.profile.id}/128`
	}
	return STEVE_HEAD
})

function isSelected(account: MinecraftCredential) {
	return selectedAccount.value?.profile.id === account.profile.id
}

function accountOptionId(account: MinecraftCredential) {
	return `account-${account.profile.id}`
}

const menuOptions = computed<ButtonMenuOption[]>(() => [
	...accounts.value.map((account) => ({
		id: accountOptionId(account),
		label: account.profile.name,
		selected: isSelected(account),
		action: () => {
			if (!isSelected(account)) void setAccount(account)
		},
		trailingAction: {
			label: formatMessage(messages.removeAccount),
			icon: XIcon,
			color: 'red' as const,
			action: () => askRemoveAccount(account),
		},
	})),
	{ type: 'divider' },
	{
		id: 'add-account',
		label: formatMessage(messages.addAccount),
		icon: PlusIcon,
		disabled: loginDisabled.value,
		action: () => openLogin(),
	},
])

function getAccountAvatarUrl(account: MinecraftCredential) {
	const isSelected = account.profile.id === selectedAccount.value?.profile?.id
	if (account.refresh_token === 'offline') {
		if (isSelected && equippedHeadUrl.value) return equippedHeadUrl.value
		return offlineAccountHeads.value[account.profile.id] ?? STEVE_HEAD
	}
	if (isSelected && equippedSkin.value?.texture_key && equippedHeadUrl.value) {
		return equippedHeadUrl.value
	}
	return `https://mc-heads.net/avatar/${account.profile.id}/128`
}

async function setAccount(account: MinecraftCredential) {
	defaultUser.value = account.profile.id
	await set_default_user(account.profile.id).catch(handleError)
	await refreshValues()
	emit('change')
}

const loginModal = ref<InstanceType<typeof NewModal>>()
const offlineMode = ref(false)
const offlineUsername = ref('')
const offlineError = ref('')

function resetLoginModal() {
	offlineMode.value = false
	offlineUsername.value = ''
	offlineError.value = ''
	loginDisabled.value = false
}

function openLogin() {
	resetLoginModal()
	loginModal.value?.show()
}

async function loginMicrosoft() {
	loginDisabled.value = true
	const loggedIn = await login_flow().catch(handleSevereError)
	loginDisabled.value = false

	if (loggedIn) {
		loginModal.value?.hide()
		await setAccount(loggedIn)
	}
}

async function loginOffline() {
	const name = offlineUsername.value.trim()
	if (!/^[A-Za-z0-9_]{3,16}$/.test(name)) {
		offlineError.value = formatMessage(messages.offlineInvalid)
		return
	}

	loginDisabled.value = true
	offlineError.value = ''
	try {
		const loggedIn = await login_offline(name)
		loginModal.value?.hide()
		if (loggedIn) {
			await setAccount(loggedIn)
		}
	} catch (error) {
		const raw = error instanceof Error ? error.message : String(error)
		offlineError.value = /already taken/i.test(raw) ? formatMessage(messages.offlineTaken) : raw
	} finally {
		loginDisabled.value = false
	}
}

function askRemoveAccount(account: MinecraftCredential) {
	accountToRemove.value = account
	removeAccountModal.value?.show()
}

async function confirmRemoveAccount() {
	const account = accountToRemove.value
	accountToRemove.value = null
	if (!account) return
	await logout(account.profile.id)
}

async function logout(id: string) {
	await remove_user(id).catch(handleError)
	await refreshValues()
	if (!selectedAccount.value && accounts.value.length > 0) {
		await setAccount(accounts.value[0])
	} else {
		emit('change')
	}
}

useAppEvent('process', async (e) => {
	if (e.event === 'launched') {
		await refreshValues()
	}
})

const messages = defineMessages({
	notSignedIn: {
		id: 'minecraft-account.not-signed-in',
		defaultMessage: 'Not signed in',
	},
	addAccount: {
		id: 'minecraft-account.add-account',
		defaultMessage: 'Add account',
	},
	removeAccount: {
		id: 'minecraft-account.remove-account',
		defaultMessage: 'Remove account',
	},
	removeAccountTitle: {
		id: 'minecraft-account.remove-account.title',
		defaultMessage: 'Remove this account?',
	},
	removeAccountDescription: {
		id: 'minecraft-account.remove-account.description',
		defaultMessage:
			'The account {name} will be removed from Ballant. You can sign in to it again later.',
	},
	removeAccountConfirm: {
		id: 'minecraft-account.remove-account.confirm',
		defaultMessage: 'Remove',
	},
	selectAccount: {
		id: 'minecraft-account.select-account',
		defaultMessage: 'Select account',
	},
	minecraftAccount: {
		id: 'minecraft-account.label',
		defaultMessage: 'Minecraft account',
	},
	signInToMinecraft: {
		id: 'minecraft-account.sign-in',
		defaultMessage: 'Sign in to Minecraft',
	},
	chooseAccountType: {
		id: 'minecraft-account.choose-account-type',
		defaultMessage: 'How do you want to sign in?',
	},
	microsoftAccount: {
		id: 'minecraft-account.microsoft-account',
		defaultMessage: 'Microsoft account',
	},
	offlineAccount: {
		id: 'minecraft-account.offline-account',
		defaultMessage: 'Offline account',
	},
	offlineUsernameLabel: {
		id: 'minecraft-account.offline-username-label',
		defaultMessage: 'Username',
	},
	offlineUsernamePlaceholder: {
		id: 'minecraft-account.offline-username-placeholder',
		defaultMessage: 'Enter a username',
	},
	offlineUsernameHint: {
		id: 'minecraft-account.offline-username-hint',
		defaultMessage: '3 to 16 characters: letters, numbers and underscores.',
	},
	offlineInvalid: {
		id: 'minecraft-account.offline-invalid',
		defaultMessage: 'Invalid username. Use 3 to 16 letters, numbers or underscores.',
	},
	offlineTaken: {
		id: 'minecraft-account.offline-taken',
		defaultMessage: 'This username is already taken.',
	},
	offlineContinue: {
		id: 'minecraft-account.offline-continue',
		defaultMessage: 'Play offline',
	},
})
</script>
