const DOMAIN = 'chorizo.dpdns.org';
const RESERVED = new Set(['www', 'api', 'mail', 'ns', 'ns1', 'ns2', 'admin', 'ballant', 'dns', 'ftp', 'smtp']);
const SUBDOMAIN_RE = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/;
const HOST_RE = /^(?=.{1,253}$)(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,}$/i;
const TUNNEL_SUFFIXES = [
	'.pinggy.io',
	'.pinggy.link',
	'.pinggy.online',
	'.pinggy-free.link',
	'.pinggy-free.online',
];
const SECRET_RE = /^[a-zA-Z0-9_-]{16,80}$/;

function json(data, status = 200) {
	return Response.json(data, { status });
}

async function cloudflare(env, method, path, body) {
	const response = await fetch(`https://api.cloudflare.com/client/v4${path}`, {
		method,
		headers: {
			Authorization: `Bearer ${env.CLOUDFLARE_API_TOKEN}`,
			'Content-Type': 'application/json',
			Accept: 'application/json',
		},
		body: body === undefined ? undefined : JSON.stringify(body),
	});
	const data = await response.json().catch(() => null);
	if (!data || !data.success) {
		const message = data?.errors?.[0]?.message || `Cloudflare HTTP ${response.status}`;
		throw new Error(message);
	}
	return data.result;
}

function recordComment(secret) {
	return `ballant:${secret}`;
}

async function findRecords(env, subdomain) {
	const fqdn = `_minecraft._tcp.${subdomain}.${DOMAIN}`;
	const result = await cloudflare(
		env,
		'GET',
		`/zones/${env.CLOUDFLARE_ZONE_ID}/dns_records?type=SRV&name=${encodeURIComponent(fqdn)}`,
	);
	return Array.isArray(result) ? result : [];
}

function validateTarget(target) {
	const host = String(target || '')
		.trim()
		.toLowerCase()
		.replace(/\.$/, '');
	if (!HOST_RE.test(host) || !TUNNEL_SUFFIXES.some((suffix) => host.endsWith(suffix))) {
		return null;
	}
	return host;
}

async function handlePut(request, env) {
	let body;
	try {
		body = await request.json();
	} catch {
		return json({ error: 'Requête invalide.' }, 400);
	}
	const subdomain = String(body.subdomain || '')
		.trim()
		.toLowerCase();
	const target = validateTarget(body.target);
	const port = Number(body.port);
	const secret = String(body.secret || '');
	if (!SUBDOMAIN_RE.test(subdomain) || RESERVED.has(subdomain) || subdomain.length > 40) {
		return json({ error: 'Sous-domaine invalide ou réservé.' }, 400);
	}
	if (!target) {
		return json({ error: 'Cible de tunnel invalide.' }, 400);
	}
	if (!Number.isInteger(port) || port < 1 || port > 65535) {
		return json({ error: 'Port invalide.' }, 400);
	}
	if (!SECRET_RE.test(secret)) {
		return json({ error: 'Secret invalide.' }, 400);
	}
	const zoneId = env.CLOUDFLARE_ZONE_ID;
	const existing = await findRecords(env, subdomain);
	if (existing.length) {
		const record = existing[0];
		if (record.comment !== recordComment(secret)) {
			return json({ error: 'Ce sous-domaine est déjà utilisé par un autre serveur.' }, 409);
		}
		await cloudflare(env, 'PUT', `/zones/${zoneId}/dns_records/${record.id}`, {
			type: 'SRV',
			name: `_minecraft._tcp.${subdomain}`,
			ttl: 60,
			comment: recordComment(secret),
			data: {
				service: '_minecraft',
				proto: '_tcp',
				name: subdomain,
				priority: 0,
				weight: 5,
				port,
				target,
			},
		});
	} else {
		await cloudflare(env, 'POST', `/zones/${zoneId}/dns_records`, {
			type: 'SRV',
			name: `_minecraft._tcp.${subdomain}`,
			ttl: 60,
			comment: recordComment(secret),
			data: {
				service: '_minecraft',
				proto: '_tcp',
				name: subdomain,
				priority: 0,
				weight: 5,
				port,
				target,
			},
		});
	}
	return json({ ok: true, address: `${subdomain}.${DOMAIN}` });
}

async function handleDelete(url, env) {
	const subdomain = String(url.searchParams.get('subdomain') || '')
		.trim()
		.toLowerCase();
	const secret = String(url.searchParams.get('secret') || '');
	if (!SUBDOMAIN_RE.test(subdomain) || !SECRET_RE.test(secret)) {
		return json({ error: 'Requête invalide.' }, 400);
	}
	const zoneId = env.CLOUDFLARE_ZONE_ID;
	const existing = await findRecords(env, subdomain);
	for (const record of existing) {
		if (record.comment !== recordComment(secret)) {
			return json({ error: 'Ce sous-domaine appartient à un autre serveur.' }, 403);
		}
	}
	for (const record of existing) {
		await cloudflare(env, 'DELETE', `/zones/${zoneId}/dns_records/${record.id}`);
	}
	return json({ ok: true });
}

export default {
	async fetch(request, env) {
		const url = new URL(request.url);
		try {
			if (url.pathname === '/srv' && request.method === 'PUT') {
				return await handlePut(request, env);
			}
			if (url.pathname === '/srv' && request.method === 'DELETE') {
				return await handleDelete(url, env);
			}
			return json({ error: 'Introuvable.' }, 404);
		} catch (error) {
			return json({ error: error?.message || 'Erreur Cloudflare.' }, 502);
		}
	},
};
