import {afterEach, expect, it, vi} from 'vitest';
import {cleanup, fireEvent, render, screen} from '@testing-library/react';
import {PiSettings} from './PiSettings';
import {DesktopUpdateSettings, type UpdateApi} from './DesktopUpdateSettings';

afterEach(cleanup);

it('unsupported Pi is distinct from a missing installation and cannot grant a workspace', async () => {
  const authorize = vi.fn();
  render(<PiSettings api={{read:async()=>({platformSupported:false,installed:false,version:null,scopes:[]}),authorize,revoke:vi.fn()}}/>);
  await screen.findByText('该平台尚未支持');
  expect(screen.queryByRole('textbox')).toBeNull();
  expect(authorize).not.toHaveBeenCalled();
});

it('unsupported updates do not perform a check, download or install', async () => {
  const api:UpdateApi={status:async()=>({state:'UNSUPPORTED',currentVersion:'0.1.0',version:null,notes:null,releaseUrl:null,downloaded:0,total:null,error:'PLATFORM_NOT_YET_SUPPORTED'}),check:vi.fn(),download:vi.fn(),install:vi.fn(),openRelease:vi.fn()};
  render(<DesktopUpdateSettings updateApi={api}/>);
  await screen.findByText('该平台尚未支持');
  expect(screen.queryByRole('button')).toBeNull();
  expect(api.check).not.toHaveBeenCalled();
  expect(api.download).not.toHaveBeenCalled();
  expect(api.install).not.toHaveBeenCalled();
});
