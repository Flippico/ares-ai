import { FlpDescriptions } from '@flippico/design-system/descriptions';
import type { ReactNode } from 'react';

export type Fact = [string, ReactNode];

export const Facts = ({ facts }: { facts: Fact[] }) => (
  <FlpDescriptions className="facts" size="s" items={facts.map(([label, value]) => ({ label, value }))} />
);
