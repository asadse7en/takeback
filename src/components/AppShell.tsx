import { Outlet } from 'react-router-dom';

export default function AppShell() {
  return (
    <div className="app-shell min-h-screen min-w-[960px] text-ink">
      <main className="app-main" aria-label="Page content">
        <Outlet />
      </main>
    </div>
  );
}
