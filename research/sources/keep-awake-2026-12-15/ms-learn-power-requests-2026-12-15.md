# Microsoft Learn: power requests (excerpts)

Retrieved 2026-12-15.

## PowerCreateRequest

Origin: <https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-powercreaterequest>

`HANDLE PowerCreateRequest([in] PREASON_CONTEXT Context);`

"If the function succeeds, the return value is a handle to the power request object. If the function fails, the return value is INVALID_HANDLE_VALUE. To get extended error information, call GetLastError."

"When the power request object is no longer needed, use the CloseHandle function to free the handle and clean up the object."

Minimum supported client: Windows 7. DLL: Kernel32.dll.

## PowerSetRequest

Origin: <https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-powersetrequest>

`BOOL PowerSetRequest([in] HANDLE PowerRequest, [in] POWER_REQUEST_TYPE RequestType);`

"Increments the count of power requests of the specified type for a power request object."

| Value | Description |
| --- | --- |
| PowerRequestDisplayRequired | The display remains on even if there is no user input for an extended period of time. **Note:** A **PowerRequestSystemRequired** must be taken in addition to a **PowerRequestDisplayRequired** to ensure the display stays on and the system does not enter sleep for the duration of the request. |
| PowerRequestSystemRequired | The system continues to run instead of entering sleep after a period of user inactivity. |

"If the function fails, it returns zero."

Remarks: "On Modern Standby systems on DC power, system and execution required power requests are terminated 5 minutes after the system sleep timeout has expired." "Except for PowerRequestAwayModeRequired on Traditional Sleep (S3) systems, power requests are terminated upon user-initiated system sleep entry (power button, lid close or selecting Sleep from the Start menu)." Best practice: give a reason string in REASON_CONTEXT; call PowerClearRequest as soon as the scenario is finished; clean up all request objects and handles before the process exits.

## REASON_CONTEXT

Origin: <https://learn.microsoft.com/en-us/windows/win32/api/minwinbase/ns-minwinbase-reason_context>

`Version` must be `POWER_REQUEST_CONTEXT_VERSION`. `Flags` = `POWER_REQUEST_CONTEXT_SIMPLE_STRING` (0x1): `Reason.SimpleReasonString` holds "a simple, non-localizable string that describes the reason for the power request."

"It is safe to pass read-only strings as the SimpleReasonString ... because the PowerCreateRequest and SetWaitableTimerEx functions read from the strings and do not write to them."
