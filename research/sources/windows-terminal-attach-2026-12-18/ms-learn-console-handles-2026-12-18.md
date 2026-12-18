# Microsoft Learn excerpts: console attachment and standard handles

Retrieved 2026-12-18 through the Microsoft Learn documentation service, for #204. Excerpts, verbatim; headings name each page and its origin.

## AttachConsole function

Origin: <https://learn.microsoft.com/en-us/windows/console/attachconsole>

> Attaches the calling process to the console of the specified process as a client application.
>
> `BOOL WINAPI AttachConsole(_In_ DWORD dwProcessId);`
>
> **ATTACH_PARENT_PROCESS** `(DWORD)-1`: Use the console of the parent of the current process.
>
> A process can be attached to at most one console. If the calling process is already attached to a console, the error code returned is **ERROR_ACCESS_DENIED**. If the specified process does not have a console, the error code returned is **ERROR_INVALID_HANDLE**. If the specified process does not exist, the error code returned is **ERROR_INVALID_PARAMETER**.
>
> This function is primarily useful to applications that were linked with **/SUBSYSTEM:WINDOWS**, which implies to the operating system that a console is not needed before entering the program's main method. In that instance, the standard handles retrieved with **GetStdHandle** will likely be invalid on startup until **AttachConsole** is called. The exception to this is if the application is launched with handle inheritance by its parent process.

## /SUBSYSTEM (Specify Subsystem)

Origin: <https://learn.microsoft.com/en-us/cpp/build/reference/subsystem-specify-subsystem>

> **CONSOLE** Win32 character-mode application. The operating system provides a console for console applications. If `main` or `wmain` is defined for native code, `int main(array<String ^> ^)` is defined for managed code, or you build the application completely by using `/clr:safe`, CONSOLE is the default.
>
> **WINDOWS** The application doesn't require a console, probably because it creates its own windows for interaction with the user. If `WinMain` or `wWinMain` is defined for native code, [...] `WINDOWS` is the default.

## GetStdHandle function, Remarks

Origin: <https://learn.microsoft.com/windows/console/getstdhandle#remarks>

> The standard handles of a process on entry of the main method are dictated by the configuration of the **/SUBSYSTEM** flag passed to the linker when the application was built. Specifying **/SUBSYSTEM:CONSOLE** requests that the operating system fill the handles with a console session on startup, if the parent didn't already fill the standard handle table by inheritance. On the contrary, **/SUBSYSTEM:WINDOWS** implies that the application does not need a console and will likely not be making use of the standard handles. More information on handle inheritance can be found in the documentation for **STARTF_USESTDHANDLES**.

## CreateFileW function, Remarks, Consoles

Origin: <https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew#remarks>

> The **CreateFile** function can create a handle to console input (CONIN$). If the process has an open handle to it as a result of inheritance or duplication, it can also create a handle to the active screen buffer (CONOUT$). The calling process must be attached to an inherited console or one allocated by the AllocConsole function.
>
> *lpFileName*: CONOUT$ gets a handle to the active screen buffer, even if the SetStdHandle function redirects the standard output handle.
>
> *dwDesiredAccess*: `GENERIC_READ | GENERIC_WRITE` is preferred, but either one can limit access.
>
> *dwShareMode*: When opening CONIN$, specify **FILE_SHARE_READ**. When opening CONOUT$, specify **FILE_SHARE_WRITE**. If the calling process inherits the console, or if a child process should be able to access the console, this parameter must be `FILE_SHARE_READ | FILE_SHARE_WRITE`.
>
> *dwCreationDisposition*: You should specify **OPEN_EXISTING** when using **CreateFile** to open the console.
>
> *dwFlagsAndAttributes*, *hTemplateFile*: Ignored.
