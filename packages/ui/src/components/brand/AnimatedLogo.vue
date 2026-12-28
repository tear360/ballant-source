<template>
	<div>
		<svg class="rotate outer" width="100%" height="100%" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
			<circle
				cx="50"
				cy="50"
				r="44"
				fill="none"
				stroke="var(--color-brand)"
				stroke-width="6"
				stroke-linecap="round"
				stroke-dasharray="160 116"
			/>
		</svg>
		<svg class="rotate inner" width="100%" height="100%" viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
			<circle
				cx="50"
				cy="50"
				r="33"
				fill="none"
				stroke="var(--color-brand)"
				stroke-width="5"
				stroke-linecap="round"
				stroke-dasharray="90 118"
			/>
		</svg>
		<svg width="100%" height="100%" viewBox="0 0 96 96" xmlns="http://www.w3.org/2000/svg">
			<g transform="translate(8 6)" fill="none">
				<circle cx="40" cy="12" r="6" fill="var(--color-brand)" />
				<path
					d="M40 12 52 50"
					stroke="var(--color-brand)"
					stroke-width="6"
					stroke-linecap="round"
				/>
				<circle cx="54" cy="56" r="13" fill="var(--color-brand)" />
				<path
					d="M12 50Q22 70 40 72"
					stroke="var(--color-brand)"
					stroke-width="6"
					stroke-linecap="round"
				/>
			</g>
		</svg>
	</div>
</template>

<style scoped>
div {
	height: 5rem;

	svg {
		width: 5rem;
		height: 5rem;
		position: absolute;
		&.rotate {
			animation: rotate 4s infinite linear;
			&.inner {
				animation: rotate 6s infinite linear reverse;
			}
		}
	}
}

@keyframes rotate {
	0% {
		transform: rotate(0);
	}
	100% {
		transform: rotate(360deg);
	}
}
</style>
