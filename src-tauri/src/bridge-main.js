(() => {
	if (window.location.origin !== '__VIKUNJA_ORIGIN__') {
		return
	}

	const invoke = (command, args) => window.__TAURI_INTERNALS__.invoke(command, args)
		.catch(error => Promise.reject(new Error(String(error))))

	const listeners = {}
	Object.defineProperty(window, '__vikunjaDesktopDispatch', {
		value: (name, payload) => listeners[name]?.(payload),
	})

	window.vikunjaDesktop = Object.freeze({
		isDesktop: true,
		startOAuthLogin: apiUrl => invoke('start_oauth_login', {apiUrl}),
		onOAuthTokens: callback => {
			listeners.tokens = callback
		},
		onOAuthError: callback => {
			listeners.error = callback
		},
		refreshToken: (apiUrl, refreshToken) => invoke('refresh_token', {apiUrl, refreshToken}),
		updateQuickEntryShortcut: shortcut => {
			invoke('update_quick_entry_shortcut', {shortcut})
		},
	})

	const zoomActions = {'=': 'in', '+': 'in', '-': 'out', '0': 'reset'}
	window.addEventListener('keydown', event => {
		const action = zoomActions[event.key]
		if (!action || !event.ctrlKey || event.altKey || event.metaKey) {
			return
		}
		event.preventDefault()
		invoke('zoom', {action})
	}, true)
})()
