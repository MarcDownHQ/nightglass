import { describe, expect, it } from 'vitest';
import { serverAddress } from './serverAddress';

describe('TV server addresses', () => {
  it('uses HTTPS for new addresses and leaves a required empty field empty', () => {
    expect(serverAddress('example.test:8080')).toEqual({
      prefix: 'https://', address: 'example.test:8080', value: 'https://example.test:8080',
    });
    expect(serverAddress('', 'http://').value).toBe('');
    expect(serverAddress('  HTTP://')).toEqual({ prefix: 'http://', address: '', value: '' });
  });

  it('preserves the rest of the address when changing schemes', () => {
    const suffix = '[::1]:8080/Live%20TV?q=ABC#section';
    const saved = serverAddress('http://' + suffix);
    expect(saved.prefix).toBe('http://');
    expect(serverAddress(saved.address, 'https://').value).toBe('https://' + suffix);
  });

  it('accepts a pasted scheme over the current selection', () => {
    expect(serverAddress('  HTTPS://example.test/path', 'http://').value).toBe('https://example.test/path');
    expect(serverAddress('//example.test/path', 'http://').value).toBe('http://example.test/path');
  });

  it('keeps the first protocol on repeated prefixes and rejects whitespace as a host', () => {
    expect(serverAddress('https://http://example.test')).toEqual({
      prefix: 'https://', address: 'example.test', value: 'https://example.test',
    });
    expect(serverAddress('https://   ')).toEqual({ prefix: 'https://', address: '', value: '' });
  });

  it('leaves other schemes for the existing address validator to reject', () => {
    expect(serverAddress('ftp://example.test').value).toBe('ftp://example.test');
  });
});
