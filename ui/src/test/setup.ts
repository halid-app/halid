import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';
import { resetApp } from '../store/app';

afterEach(() => {
  cleanup();
  resetApp();
});
