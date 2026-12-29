<template>
	<ConfirmModal
		ref="firstModal"
		:title="formatMessage(messages.title)"
		:description="formatMessage(messages.description, { name: serverName })"
		:proceed-label="formatMessage(messages.continueLabel)"
		:markdown="false"
		@proceed="openTypingStep"
	/>
	<NewModal ref="confirmModal" :header="formatMessage(messages.confirmTitle)" max-width="480px">
		<div class="flex flex-col gap-4">
			<p class="m-0 text-secondary">
				{{ formatMessage(messages.confirmDescription, { name: serverName }) }}
			</p>
			<div
				v-if="accountLoading"
				class="flex items-center gap-2 text-sm text-secondary"
				role="status"
			>
				<SpinnerIcon class="size-4 animate-spin" />
				{{ formatMessage(messages.accountLoading) }}
			</div>
			<Admonition v-else-if="accountError" type="critical" class="shadow-none">
				{{ accountError }}
			</Admonition>
			<template v-else>
				<label class="flex flex-col gap-1.5">
					<span class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.usernameLabel) }}
					</span>
					<Input
						v-model="typedUsername"
						:placeholder="formatMessage(messages.usernamePlaceholder)"
						autocomplete="off"
						autocapitalize="off"
						spellcheck="false"
						maxlength="16"
						@keydown.enter.prevent="submitFromEnter"
					/>
				</label>
				<p v-if="typedUsername.trim() && !matches" class="m-0 text-sm text-red" role="alert">
					{{ formatMessage(messages.mismatch) }}
				</p>
			</template>
		</div>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="quiet" @click="confirmModal?.hide()">
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button type="colored" color="red" :disabled="!canConfirm" @click="submit">
					{{ formatMessage(commonMessages.deleteLabel) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { SpinnerIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	ConfirmModal,
	defineMessages,
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, nextTick, ref } from 'vue'

import { get_default_user, users } from '@/helpers/auth'

const emit = defineEmits<{
	confirm: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	title: { id: 'hosting.local.delete.title', defaultMessage: 'Supprimer ce serveur ?' },
	description: {
		id: 'hosting.local.delete.description',
		defaultMessage:
			'Es-tu sûr de vouloir supprimer le serveur {name} ? Tous ses fichiers seront supprimés définitivement.',
	},
	continueLabel: { id: 'hosting.local.delete.continue', defaultMessage: 'Continuer' },
	confirmTitle: {
		id: 'hosting.local.delete.confirm-title',
		defaultMessage: 'Confirmer la suppression',
	},
	confirmDescription: {
		id: 'hosting.local.delete.confirm-description',
		defaultMessage:
			'Pour supprimer définitivement {name}, tape le pseudo du compte actuellement utilisé.',
	},
	usernameLabel: {
		id: 'hosting.local.delete.username-label',
		defaultMessage: 'Pseudo du compte actuel',
	},
	usernamePlaceholder: {
		id: 'hosting.local.delete.username-placeholder',
		defaultMessage: 'Ton pseudo',
	},
	mismatch: {
		id: 'hosting.local.delete.mismatch',
		defaultMessage: 'Le pseudo ne correspond pas au compte actuellement utilisé.',
	},
	accountLoading: {
		id: 'hosting.local.delete.account-loading',
		defaultMessage: 'Vérification du compte actuel...',
	},
	noAccount: {
		id: 'hosting.local.delete.no-account',
		defaultMessage:
			'Aucun compte Minecraft n’est actuellement utilisé. Choisis un compte dans la barre latérale avant de supprimer le serveur.',
	},
	accountError: {
		id: 'hosting.local.delete.account-error',
		defaultMessage: 'Impossible de vérifier le compte actuellement utilisé.',
	},
})

const firstModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const confirmModal = ref<InstanceType<typeof NewModal> | null>(null)
const serverName = ref('')
const accountName = ref('')
const accountLoading = ref(false)
const accountError = ref('')
const typedUsername = ref('')
let accountRequest = 0

const matches = computed(
	() =>
		!!accountName.value &&
		typedUsername.value.trim().toLowerCase() === accountName.value.trim().toLowerCase(),
)
const canConfirm = computed(() => !accountLoading.value && !!accountName.value && matches.value)

async function loadCurrentAccount() {
	const request = ++accountRequest
	accountLoading.value = true
	accountError.value = ''
	accountName.value = ''
	try {
		const defaultUserId = await get_default_user()
		const list = await users()
		if (request !== accountRequest) return
		const accounts = Array.isArray(list) ? list : []
		const current = accounts.find((account) => account.profile?.id === defaultUserId)
		accountName.value = current?.profile?.name ?? ''
		if (!accountName.value) accountError.value = formatMessage(messages.noAccount)
	} catch {
		if (request !== accountRequest) return
		accountError.value = formatMessage(messages.accountError)
	} finally {
		if (request === accountRequest) accountLoading.value = false
	}
}

function show(name: string) {
	accountRequest++
	serverName.value = name
	typedUsername.value = ''
	accountName.value = ''
	accountError.value = ''
	accountLoading.value = false
	firstModal.value?.show()
}

async function openTypingStep() {
	typedUsername.value = ''
	await nextTick()
	confirmModal.value?.show()
	void loadCurrentAccount()
}

function submit() {
	if (!canConfirm.value) return
	confirmModal.value?.hide()
	emit('confirm')
}

function submitFromEnter() {
	if (canConfirm.value) submit()
}

defineExpose({ show })
</script>
