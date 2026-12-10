# Virtual-Key Codes (excerpt)

Source: Microsoft Learn, "Virtual-Key Codes", <https://learn.microsoft.com/en-us/windows/win32/inputdev/virtual-key-codes>, retrieved 2026-12-10 through the Microsoft Learn documentation connector. The rows below are the page's table for the keys of a keyboard, as the page gives them; mouse buttons, IME, browser, media, launch and gamepad rows are left out.

| Constant | Value | Description |
| --- | --- | --- |
| `VK_BACK` | 0x08 | Backspace key |
| `VK_TAB` | 0x09 | Tab key |
| `VK_CLEAR` | 0x0C | Clear key |
| `VK_RETURN` | 0x0D | Enter key |
| `VK_SHIFT` | 0x10 | Shift key |
| `VK_CONTROL` | 0x11 | Ctrl key |
| `VK_MENU` | 0x12 | Alt key |
| `VK_PAUSE` | 0x13 | Pause key |
| `VK_CAPITAL` | 0x14 | Caps lock key |
| `VK_ESCAPE` | 0x1B | Esc key |
| `VK_SPACE` | 0x20 | Spacebar key |
| `VK_PRIOR` | 0x21 | Page up key |
| `VK_NEXT` | 0x22 | Page down key |
| `VK_END` | 0x23 | End key |
| `VK_HOME` | 0x24 | Home key |
| `VK_LEFT` | 0x25 | Left arrow key |
| `VK_UP` | 0x26 | Up arrow key |
| `VK_RIGHT` | 0x27 | Right arrow key |
| `VK_DOWN` | 0x28 | Down arrow key |
| `VK_SNAPSHOT` | 0x2C | Print screen key |
| `VK_INSERT` | 0x2D | Insert key |
| `VK_DELETE` | 0x2E | Delete key |
| 0 to 9 | 0x30 to 0x39 | 0 key to 9 key |
| A to Z | 0x41 to 0x5A | A key to Z key |
| `VK_LWIN` | 0x5B | Left Windows logo key |
| `VK_RWIN` | 0x5C | Right Windows logo key |
| `VK_APPS` | 0x5D | Application key |
| `VK_NUMPAD0` to `VK_NUMPAD9` | 0x60 to 0x69 | Numeric keypad 0 key to Numeric keypad 9 key |
| `VK_MULTIPLY` | 0x6A | Multiply key |
| `VK_ADD` | 0x6B | Add key |
| `VK_SUBTRACT` | 0x6D | Subtract key |
| `VK_DECIMAL` | 0x6E | Decimal key |
| `VK_DIVIDE` | 0x6F | Divide key |
| `VK_F1` to `VK_F24` | 0x70 to 0x87 | F1 key to F24 key |
| `VK_NUMLOCK` | 0x90 | Num lock key |
| `VK_SCROLL` | 0x91 | Scroll lock key |
| `VK_LSHIFT` | 0xA0 | Left Shift key |
| `VK_RSHIFT` | 0xA1 | Right Shift key |
| `VK_LCONTROL` | 0xA2 | Left Ctrl key |
| `VK_RCONTROL` | 0xA3 | Right Ctrl key |
| `VK_LMENU` | 0xA4 | Left Alt key |
| `VK_RMENU` | 0xA5 | Right Alt key |
| `VK_OEM_1` | 0xBA | It can vary by keyboard. For the US ANSI keyboard, the Semicolon and Colon key |
| `VK_OEM_PLUS` | 0xBB | For any country/region, the Equals and Plus key |
| `VK_OEM_COMMA` | 0xBC | For any country/region, the Comma and Less Than key |
| `VK_OEM_MINUS` | 0xBD | For any country/region, the Dash and Underscore key |
| `VK_OEM_PERIOD` | 0xBE | For any country/region, the Period and Greater Than key |
| `VK_OEM_2` | 0xBF | It can vary by keyboard. For the US ANSI keyboard, the Forward Slash and Question Mark key |
| `VK_OEM_3` | 0xC0 | It can vary by keyboard. For the US ANSI keyboard, the Grave Accent and Tilde key |
| `VK_OEM_4` | 0xDB | It can vary by keyboard. For the US ANSI keyboard, the Left Brace key |
| `VK_OEM_5` | 0xDC | It can vary by keyboard. For the US ANSI keyboard, the Backslash and Pipe key |
| `VK_OEM_6` | 0xDD | It can vary by keyboard. For the US ANSI keyboard, the Right Brace key |
| `VK_OEM_7` | 0xDE | It can vary by keyboard. For the US ANSI keyboard, the Apostrophe and Double Quotation Mark key |
| `VK_OEM_102` | 0xE2 | It can vary by keyboard. For the European ISO keyboard, the Backslash and Pipe key |

The page's Remarks: do not rely on `VK_LWIN` (0x5B) with `VK_F17` (0x80) to switch a setting permanently; the system uses these keys at shutdown to reset settings.
