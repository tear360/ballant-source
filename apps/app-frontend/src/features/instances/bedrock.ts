export const BEDROCK_GAME_VERSION = 'bedrock'

export function isBedrockInstance(instance?: { game_version?: string | null } | null): boolean {
	return instance?.game_version === BEDROCK_GAME_VERSION
}
