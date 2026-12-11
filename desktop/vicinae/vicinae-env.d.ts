/// <reference types="@vicinae/api">

/*
 * This file is auto-generated from the extension's manifest.
 * Do not modify manually. Instead, update the `package.json` file.
 */

type ExtensionPreferences = {
  
}

declare type Preferences = ExtensionPreferences

declare namespace Preferences {
  /** Command: Open Workspace */
	export type Open = ExtensionPreferences & {
		/** TTA Binary - Path or executable name for tta (defaults to PATH, ~/.local/bin/tta, ~/.cargo/bin/tta) */
		"ttaPath": string;

		/** Project Roots - Optional colon-separated ordered --root paths (leave blank to use TTA environment defaults) */
		"roots": string;

		/** tmux Socket Name - Optional tmux socket label (--socket-name) */
		"socketName": string;

		/** tmux Socket Path - Optional tmux socket path (--socket-path) */
		"socketPath": string;

		/** Desktop Windows - List live desktop windows alongside tmux sessions and project directories */
		"showWindows": boolean;

		/** Terminal Launcher - Optional terminal launcher override passed to tta --terminal-program (defaults to TTA_TERMINAL or xdg-terminal-exec) */
		"terminalProgram": string;
	}
}

declare namespace Arguments {
  /** Command: Open Workspace */
	export type Open = {
		
	}
}