(() => {
	if (window.location.origin !== '__VIKUNJA_ORIGIN__') {
		return
	}

	const invoke = (command, args) => {
		window.__TAURI_INTERNALS__.invoke(command, args)
	}

	window.quickEntry = Object.freeze({
		close: () => invoke('quick_entry_close'),
		resize: (width, height) => invoke('quick_entry_resize', {width, height}),
		showMainWindow: () => invoke('quick_entry_show_main_window'),
	})
})()
